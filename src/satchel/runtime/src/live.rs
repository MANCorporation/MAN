//! What a running app has outside its sandbox: a pill in the MAN Bar, global keys,
//! and the events that come back.
//!
//! $XDG_RUNTIME_DIR/satchel-live/PID/state.json   read by the desktop (id, name, icon, pill, shortcuts)
//! $XDG_RUNTIME_DIR/satchel-live/PID/control      the desktop and a second start write here
//!
//! The app itself sees neither.
use satchel_format::{Manifest, Problem, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How the app was opened.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Opening {
    #[serde(default)]
    pub action: Option<String>,
    #[serde(default)]
    pub files: Vec<PathBuf>,
}

impl Opening {
    pub fn from_args(args: &[&str]) -> Result<Self> {
        let mut o = Self::default();
        let mut a = args.iter();
        while let Some(x) = a.next() {
            if *x == "--action" {
                o.action = a.next().map(|s| s.to_string());
                continue;
            }
            let p = Path::new(x).canonicalize().map_err(|e| Problem::new(format!("{x}: {e}"), "Check the file's name."))?;
            if o.files.len() < 100 {
                o.files.push(p);
            }
        }
        Ok(o)
    }
}

#[derive(Default)]
struct Inner {
    state: Value,
    written: Option<Instant>,
    listeners: Vec<UnixStream>,
    early: Vec<Value>,
    files: VecDeque<PathBuf>,
    children: Vec<Child>,
}

pub struct Live {
    pub dir: PathBuf,
    inner: Mutex<Inner>,
}

fn all() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("satchel-live"))
}

fn alive(dir: &Path) -> bool {
    dir.file_name().is_some_and(|p| Path::new("/proc").join(p).exists())
}

/// Tells an already open app about the new opening; false if it is not open.
pub fn tell(id: &str, o: &Opening) -> bool {
    let Some(all) = all() else { return false };
    for e in fs::read_dir(all).into_iter().flatten().flatten() {
        let dir = e.path();
        let state: Value = fs::read(dir.join("state.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        if state["id"] == id && alive(&dir) {
            if let Ok(mut s) = UnixStream::connect(dir.join("control")) {
                let _ = s.write_all(format!("{}\n", json!({ "event": "open", "opening": o })).as_bytes());
                return true;
            }
        }
    }
    false
}

fn setting(schema: &str, key: &str) -> String {
    let o = Command::new("gsettings").args(["get", schema, key]).stderr(Stdio::null()).output();
    o.map(|o| String::from_utf8_lossy(&o.stdout).trim().trim_matches('\'').to_owned()).unwrap_or_default()
}

pub fn look() -> Value {
    let s = "org.gnome.desktop.interface";
    json!({ "dark": setting(s, "color-scheme") == "prefer-dark", "accent": setting(s, "accent-color"), "font": setting(s, "font-name") })
}

/// Is a Focus mode on? Which one is the user's business.
pub fn focus() -> bool {
    !setting("com.man.focus", "active").is_empty()
}

impl Live {
    /// For questions before the app runs.
    pub fn none() -> Arc<Self> {
        Arc::new(Self { dir: PathBuf::new(), inner: Mutex::default() })
    }

    pub fn new(m: &Manifest, icon: Option<&Path>, runtime: &Path, o: Opening) -> Result<Arc<Self>> {
        let failed = |e: std::io::Error| Problem::new(format!("Starting the app: {e}"), "Restart the computer.");
        let all = runtime.join("satchel-live");
        for e in fs::read_dir(&all).into_iter().flatten().flatten() {
            if !alive(&e.path()) {
                let _ = fs::remove_dir_all(e.path());
            }
        }
        let dir = all.join(std::process::id().to_string());
        DirBuilder::new().recursive(true).mode(0o700).create(&dir).map_err(failed)?;
        let me = Self { dir, inner: Mutex::default() };
        {
            let mut i = me.inner.lock().unwrap();
            i.state = json!({ "id": m.id, "name": m.name, "icon": icon, "pill": null, "shortcuts": [] });
            me.write(&mut i);
        }
        me.opened(o);
        Ok(Arc::new(me))
    }

    fn write(&self, i: &mut Inner) {
        // At most ten changes a second reach the bar.
        if let Some(t) = i.written {
            std::thread::sleep(Duration::from_millis(100).saturating_sub(t.elapsed()));
        }
        let part = self.dir.join(".state");
        let done = OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&part).and_then(|mut f| f.write_all(i.state.to_string().as_bytes()));
        if done.is_ok() {
            let _ = fs::rename(&part, self.dir.join("state.json"));
        }
        i.written = Some(Instant::now());
    }

    fn set(&self, key: &str, v: Value) {
        let mut i = self.inner.lock().unwrap();
        if i.state[key] != v {
            i.state[key] = v;
            self.write(&mut i);
        }
    }

    pub fn pill(&self, v: Value) {
        self.set("pill", v);
    }

    pub fn shortcuts(&self, v: Value) {
        self.set("shortcuts", v);
    }

    fn opened(&self, o: Opening) {
        let action = o.action.clone();
        let files = o.files.len();
        self.inner.lock().unwrap().files.extend(o.files);
        self.send(json!({ "event": "opened", "action": action, "files": files }));
    }

    pub fn next_file(&self) -> Option<(String, File)> {
        loop {
            let p = self.inner.lock().unwrap().files.pop_front()?;
            let f = OpenOptions::new().read(true).custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32).open(&p);
            if let Some(f) = f.ok().filter(|f| f.metadata().is_ok_and(|m| m.is_file())) {
                return Some((p.file_name().unwrap_or_default().to_string_lossy().into_owned(), f));
            }
        }
    }

    pub fn send(&self, v: Value) {
        let mut i = self.inner.lock().unwrap();
        if i.listeners.is_empty() {
            if i.early.len() < 50 {
                i.early.push(v);
            }
            return;
        }
        let line = format!("{v}\n");
        i.listeners.retain_mut(|l| l.write_all(line.as_bytes()).is_ok());
    }

    pub fn subscribe(self: &Arc<Self>, mut client: UnixStream) {
        // An app that does not read its events must not hold up the others.
        let _ = client.set_write_timeout(Some(Duration::from_millis(200)));
        let mut i = self.inner.lock().unwrap();
        if i.listeners.len() >= 8 {
            return;
        }
        let first = i.listeners.is_empty() && i.state["watching"].is_null();
        for v in std::mem::take(&mut i.early) {
            let _ = client.write_all(format!("{v}\n").as_bytes());
        }
        i.listeners.push(client);
        if first {
            i.state["watching"] = json!(true);
            drop(i);
            self.watch("org.gnome.desktop.interface", |l| (l.starts_with("color-scheme") || l.starts_with("accent-color")).then(|| { let mut v = look(); v["event"] = json!("look"); v }));
            self.watch("com.man.focus", |l| l.strip_prefix("active: ").map(|v| json!({ "event": "focus", "on": v.trim() != "''" })));
        }
    }

    fn watch(self: &Arc<Self>, schema: &str, event: impl Fn(&str) -> Option<Value> + Send + 'static) {
        let Ok(mut c) = Command::new("gsettings").args(["monitor", schema]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return };
        let out = BufReader::new(c.stdout.take().unwrap());
        self.inner.lock().unwrap().children.push(c);
        let me = self.clone();
        std::thread::spawn(move || {
            for l in out.lines().map_while(std::io::Result::ok) {
                if let Some(v) = event(&l) {
                    me.send(v);
                }
            }
        });
    }

    /// Looks after a sound or camera program until it ends.
    pub fn adopt(self: &Arc<Self>, child: Child, slot: Arc<()>) {
        let id = child.id();
        self.inner.lock().unwrap().children.push(child);
        let me = self.clone();
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(200));
                let mut i = me.inner.lock().unwrap();
                let Some(at) = i.children.iter().position(|c| c.id() == id) else { break };
                if !matches!(i.children[at].try_wait(), Ok(None)) {
                    i.children.remove(at);
                    break;
                }
            }
            drop(slot);
        });
    }

    /// The desktop (a click on the pill, a global key) and a second start.
    pub fn listen(&self) {
        let Ok(l) = UnixListener::bind(self.dir.join("control")) else { return };
        for c in l.incoming().flatten() {
            let _ = c.set_read_timeout(Some(Duration::from_secs(2)));
            let mut line = String::new();
            if BufReader::new(c.take(1 << 20)).read_line(&mut line).is_err() {
                continue;
            }
            let v: Value = serde_json::from_str(&line).unwrap_or_default();
            match v["event"].as_str() {
                Some("open") => self.opened(serde_json::from_value(v["opening"].clone()).unwrap_or_default()),
                Some("bar") => self.send(json!({ "event": "bar" })),
                Some("shortcut-taken") => self.send(json!({ "event": "shortcut-taken", "id": v["id"] })),
                Some("shortcut") => self.send(json!({ "event": "shortcut", "id": v["id"] })),
                _ => {}
            }
        }
    }

    pub fn end(&self) {
        for mut c in std::mem::take(&mut self.inner.lock().unwrap().children) {
            let _ = c.kill();
            let _ = c.wait();
        }
        let _ = fs::remove_dir_all(&self.dir);
    }
}
