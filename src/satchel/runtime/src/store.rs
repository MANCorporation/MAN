//! Where everything is, what the user allowed, and the Satchels folder.
//!
//! ~/Satchels/*.satch                      the user's apps: in = installed, out = removed
//! ~/.local/share/satchel/apps/ID@STAMP/   unpacked, read-only for the app
//! ~/.local/share/satchel/apps/ID.json     which of them is current
//! ~/.local/share/satchel/state/ID.json    what the user allowed, the developer's key
//! ~/.local/share/satchel/data/ID/         the app's own files (kept when it is removed)
use rustix::fs::{flock, FlockOperation};
use satchel_format::{Manifest, Opened, Problem, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const ARCH: &str = std::env::consts::ARCH;

#[derive(Clone)]
pub struct Store {
    pub folder: PathBuf,
    root: PathBuf,
    launchers: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Current {
    pub dir: String,
    pub file: PathBuf,
    size: u64,
    mtime: i64,
    pub manifest: Manifest,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct State {
    #[serde(default)]
    pub key: String,
    /// The user has seen who made it and opened it anyway.
    #[serde(default)]
    pub opened: bool,
    #[serde(default)]
    pub internet: Option<bool>,
    #[serde(default)]
    pub notifications: Option<bool>,
    #[serde(default)]
    pub microphone: Option<bool>,
    #[serde(default)]
    pub camera: Option<bool>,
    #[serde(default)]
    pub shortcuts: Option<bool>,
    #[serde(default)]
    pub developer: Option<bool>,
    /// May show itself in the MAN Bar (yes, unless the user turned it off).
    #[serde(default = "yes")]
    pub bar: bool,
    #[serde(default = "yes")]
    pub sandbox: bool,
    /// The user already said that it should go.
    #[serde(default)]
    pub leaving: bool,
}

fn yes() -> bool {
    true
}

impl Default for State {
    fn default() -> Self {
        Self { key: String::new(), opened: false, internet: None, notifications: None, microphone: None, camera: None, shortcuts: None, developer: None, bar: true, sandbox: true, leaving: false }
    }
}

fn io(what: impl std::fmt::Display, e: std::io::Error) -> Problem {
    Problem::new(format!("{what}: {e}"), "Check that the disk is not full and that you may write there.")
}

fn private_dir(p: &Path) -> Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(p).map_err(|e| io(p.display(), e))
}

fn write_whole(path: &Path, bytes: &[u8]) -> Result<()> {
    let part = path.with_extension(format!("part{}", std::process::id()));
    let go = || -> std::io::Result<()> {
        let mut f = OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&part)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        fs::rename(&part, path)
    };
    go().map_err(|e| {
        let _ = fs::remove_file(&part);
        io(path.display(), e)
    })
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// "%20" and the like, as the notes in the Trash have them.
fn unescape(s: &str) -> Vec<u8> {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        let code = (b[i] == b'%').then(|| s.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(code.unwrap_or(b[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    out
}

fn other_developer() -> Problem {
    Problem::new("This app comes from a different developer than the one you had.", "Only use it if you trust the new developer.")
}

fn other_processor() -> Problem {
    Problem::new("This app was not made for this computer's processor.", format!("Ask its developer for a version for {ARCH}."))
}

/// What `sync` did, for the notification.
#[derive(Debug, PartialEq)]
pub enum Change {
    Added(String),
    Updated(String),
    Removed(String),
    Failed(String, Problem),
}

impl Store {
    pub fn user() -> Result<Self> {
        let home = std::env::var_os("HOME").map(PathBuf::from).filter(|h| h.is_absolute()).ok_or_else(|| Problem::new("There is no home folder.", "Sign in as a normal user."))?;
        let share = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|h| h.is_absolute()).unwrap_or_else(|| home.join(".local/share"));
        let s = Self { folder: home.join("Satchels"), root: share.join("satchel"), launchers: share.join("applications") };
        for d in ["apps", "state", "data"] {
            private_dir(&s.root.join(d))?;
        }
        Ok(s)
    }

    /// Where apps are made: all a tool with the permission `developer` sees of the user's files.
    pub fn workshop(&self) -> PathBuf {
        self.folder.with_file_name("Atelier")
    }

    pub fn app_dir(&self, c: &Current) -> PathBuf {
        self.root.join("apps").join(&c.dir)
    }

    pub fn data_dir(&self, id: &str) -> Result<PathBuf> {
        let d = self.root.join("data").join(id);
        private_dir(&d)?;
        Ok(d)
    }

    fn lock(&self) -> Result<File> {
        let p = self.root.join("lock");
        let f = OpenOptions::new().write(true).create(true).truncate(false).mode(0o600).open(&p).map_err(|e| io(p.display(), e))?;
        flock(&f, FlockOperation::LockExclusive).map_err(|e| io(p.display(), e.into()))?;
        Ok(f)
    }

    pub fn current(&self, id: &str) -> Option<Current> {
        satchel_format::check_id(id).ok()?;
        serde_json::from_slice(&fs::read(self.root.join(format!("apps/{id}.json"))).ok()?).ok()
    }

    pub fn all(&self) -> BTreeMap<String, Current> {
        let Ok(dir) = fs::read_dir(self.root.join("apps")) else { return BTreeMap::new() };
        dir.flatten()
            .filter_map(|e| e.file_name().to_str()?.strip_suffix(".json").map(str::to_owned))
            .filter_map(|id| Some((id.clone(), self.current(&id)?)))
            .collect()
    }

    /// An unreadable file counts as "nothing allowed", never as "all allowed".
    pub fn state(&self, id: &str) -> State {
        fs::read(self.root.join(format!("state/{id}.json"))).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn change_state(&self, id: &str, change: impl FnOnce(&mut State)) -> Result<()> {
        satchel_format::check_id(id)?;
        let _lock = self.lock()?;
        self.change_locked(id, change)
    }

    fn change_locked(&self, id: &str, change: impl FnOnce(&mut State)) -> Result<()> {
        let mut s = self.state(id);
        change(&mut s);
        write_whole(&self.root.join(format!("state/{id}.json")), &serde_json::to_vec_pretty(&s).unwrap())
    }

    /// Marks this unpacked app as in use for as long as the file is held.
    pub fn hold(&self, c: &Current) -> Result<File> {
        let p = self.app_dir(c).join(".use");
        let f = File::open(&p).map_err(|e| io(p.display(), e))?;
        flock(&f, FlockOperation::LockShared).map_err(|e| io(p.display(), e.into()))?;
        Ok(f)
    }

    /// Makes the installed apps match the Satchels folder.
    pub fn sync(&self) -> Result<Vec<Change>> {
        fs::create_dir_all(&self.folder).map_err(|e| io(self.folder.display(), e))?;
        let _lock = self.lock()?;
        let mut changes = Vec::new();
        let old = self.all();
        let mut wanted: BTreeMap<String, (Vec<u64>, PathBuf, Option<Opened>)> = BTreeMap::new();
        let mut unreadable = Vec::new();

        let mut files: Vec<PathBuf> = fs::read_dir(&self.folder).map_err(|e| io(self.folder.display(), e))?.flatten().map(|e| e.path()).collect();
        files.sort();
        for path in files {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if name.starts_with('.') || path.extension().is_none_or(|e| e != "satch") {
                continue;
            }
            let known = old.iter().find(|(_, c)| c.file == path && self.same_file(c) && self.app_dir(c).join(".use").exists());
            let (id, version, opened) = match known {
                Some((id, c)) => (id.clone(), c.manifest.version.clone(), None),
                None => match Opened::open(&path) {
                    Ok(o) => (o.header.manifest.id.clone(), o.header.manifest.version.clone(), Some(o)),
                    Err(p) => {
                        unreadable.push(path);
                        changes.push(Change::Failed(name, p));
                        continue;
                    }
                },
            };
            let number: Vec<u64> = version.split('.').filter_map(|p| p.parse().ok()).collect();
            // Two files of one app: the newer version counts.
            if wanted.get(&id).is_none_or(|(n, ..)| *n < number) {
                wanted.insert(id, (number, path, opened));
            }
        }

        for (id, c) in &old {
            // A file that is there but cannot be read yet may still be copying.
            if !wanted.contains_key(id) && !unreadable.contains(&c.file) {
                let _ = fs::remove_file(self.launcher(id));
                fs::remove_file(self.root.join(format!("apps/{id}.json"))).map_err(|e| io(id, e))?;
                changes.push(Change::Removed(c.manifest.name.clone()));
            }
        }
        for (id, (_, path, opened)) in wanted {
            let Some(opened) = opened else { continue };
            let name = opened.header.manifest.name.clone();
            match self.install(&id, &path, opened) {
                Ok(()) if old.contains_key(&id) => changes.push(Change::Updated(name)),
                Ok(()) => changes.push(Change::Added(name)),
                Err(p) => changes.push(Change::Failed(name, p)),
            }
        }
        self.clean();
        Ok(changes)
    }

    /// Copies a `.satch` into the folder, in the place of the one that is there.
    pub fn put(&self, file: &Path, o: &Opened) -> Result<()> {
        let m = &o.header.manifest;
        let known = self.state(&m.id).key;
        if !known.is_empty() && known != hex(&o.key) {
            return Err(other_developer());
        }
        let name = m.name.replace('/', "-");
        let free = || (1..).map(|n| self.folder.join(if n == 1 { format!("{name}.satch") } else { format!("{name} {n}.satch") })).find(|p| !p.exists()).unwrap();
        let to = self.current(&m.id).map(|c| c.file).filter(|f| f.exists()).unwrap_or_else(free);
        let part = self.folder.join(format!(".adding-{}", std::process::id()));
        fs::create_dir_all(&self.folder).map_err(|e| io(self.folder.display(), e))?;
        // The copy is read whole before it takes the place of a good one.
        let copy = || {
            fs::copy(file, &part).map_err(|e| io(to.display(), e))?;
            let c = Opened::open(&part)?;
            if c.header.manifest.id != m.id || c.key != o.key {
                return Err(Problem::new("The file changed while it was read.", "Try again."));
            }
            if !c.has_program(ARCH) {
                return Err(other_processor());
            }
            c.verify()?;
            fs::rename(&part, &to).map_err(|e| io(to.display(), e))
        };
        copy().inspect_err(|_| {
            let _ = fs::remove_file(&part);
        })
    }

    fn same_file(&self, c: &Current) -> bool {
        fs::metadata(&c.file).is_ok_and(|m| m.len() == c.size && m.mtime_nsec() + m.mtime() * 1_000_000_000 == c.mtime)
    }

    fn install(&self, id: &str, path: &Path, opened: Opened) -> Result<()> {
        let key = hex(&opened.key);
        let state = self.state(id);
        if !state.key.is_empty() && state.key != key {
            return Err(other_developer());
        }
        if !opened.has_program(ARCH) {
            return Err(other_processor());
        }
        let m = fs::metadata(path).map_err(|e| io(path.display(), e))?;
        let mut stamp = [0u8; 8];
        File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut stamp)).map_err(|e| io("/dev/urandom", e))?;
        let dir = format!("{id}@{}", hex(&stamp));
        let to = self.root.join("apps").join(&dir);
        let header = opened.unpack(&to, ARCH)?;
        write_whole(&to.join(".use"), b"")?;
        let current = Current { dir, file: path.into(), size: m.len(), mtime: m.mtime_nsec() + m.mtime() * 1_000_000_000, manifest: header.manifest };
        // The key first: from here on only this developer can update the app.
        self.change_locked(id, |s| {
            s.key = key;
            s.leaving = false;
        })?;
        write_whole(&self.root.join(format!("apps/{id}.json")), &serde_json::to_vec_pretty(&current).unwrap())?;
        self.write_launcher(id, &current)
    }

    fn launcher(&self, id: &str) -> PathBuf {
        self.launchers.join(format!("satchel-{id}.desktop"))
    }

    /// The app's icon, in a place that outlives an update: the desktop goes on using the
    /// old one for a moment.
    pub fn icon(&self, c: &Current) -> Option<PathBuf> {
        let dir = self.app_dir(c);
        let from = ["icon.svg", "icon.png"].iter().map(|i| dir.join(i)).find(|p| p.exists())?;
        let to = self.root.join("icons").join(format!("{}.{}", dir.file_name()?.to_string_lossy(), from.extension()?.to_string_lossy()));
        if !to.exists() {
            let bytes = fs::read(&from).ok()?;
            if private_dir(&self.root.join("icons")).and_then(|_| write_whole(&to, &bytes)).is_err() {
                return Some(from);
            }
        }
        Some(to)
    }

    fn write_launcher(&self, id: &str, c: &Current) -> Result<()> {
        fs::create_dir_all(&self.launchers).map_err(|e| io(self.launchers.display(), e))?;
        let esc = |s: &str| s.replace('\\', "\\\\");
        let m = &c.manifest;
        let keywords: String = m.keywords.iter().map(|k| format!("{};", esc(k).replace(';', "\\;"))).collect();
        let icon = self.icon(c).map(|p| esc(&p.to_string_lossy())).unwrap_or_else(|| "satchel-app".into());
        let groups = satchel_format::CATEGORIES.iter().find(|(n, _)| *n == m.category).map_or("", |(_, g)| g);
        let mut text = format!(
            "[Desktop Entry]\nType=Application\nName={}\nComment={}\nExec=satchel-run {id} %F\nIcon={icon}\nKeywords={keywords}\nCategories={groups}\nStartupWMClass={id}\nX-Satchel={id}\n",
            esc(&m.name),
            esc(&m.summary)
        );
        if !m.plugin.is_empty() {
            text += "NoDisplay=true\n";
        }
        let kinds = kinds(&m.opens);
        if !kinds.is_empty() {
            text += &format!("MimeType={kinds}\n");
        }
        if !m.actions.is_empty() {
            text += &format!("Actions={}\n", m.actions.iter().map(|a| format!("{};", a.id)).collect::<String>());
            for a in &m.actions {
                text += &format!("\n[Desktop Action {}]\nName={}\nExec=satchel-run {id} --action {}\n", a.id, esc(&a.name), a.id);
            }
        }
        if fs::read_to_string(self.launcher(id)).is_ok_and(|now| now == text) {
            return Ok(());
        }
        write_whole(&self.launcher(id), text.as_bytes())?;
        if !kinds.is_empty() {
            let _ = Command::new("update-desktop-database").arg("-q").arg(&self.launchers).status();
        }
        Ok(())
    }

    /// After an update of MAN: what is written about each app is as this version writes it.
    pub fn refresh(&self) -> Result<()> {
        let _lock = self.lock()?;
        for (id, c) in self.all() {
            self.write_launcher(&id, &c)?;
        }
        Ok(())
    }

    /// Files shows each app's file as the app's icon. Without one it is a Satchel, by its type.
    pub fn dress(&self) {
        for c in self.all().values() {
            if let Some(icon) = self.icon(c) {
                let _ = Command::new("gio").arg("set").arg(&c.file).args(["metadata::custom-icon", &uri(&icon)]).stderr(std::process::Stdio::null()).status();
            }
        }
    }

    /// Unpacked apps that are no longer current and not running.
    fn clean(&self) {
        let all = self.all();
        let keep: Vec<String> = all.values().map(|c| c.dir.clone()).collect();
        // Noted by a newer version of MAN in a way this one cannot read: not ours to remove.
        let newer = |id: &str| !all.contains_key(id) && self.root.join(format!("apps/{id}.json")).exists();
        let Ok(dir) = fs::read_dir(self.root.join("apps")) else { return };
        for e in dir.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if keep.contains(&name) || name.split_once('@').is_none_or(|(id, _)| newer(id)) {
                continue;
            }
            let running = File::open(e.path().join(".use")).is_ok_and(|f| flock(&f, FlockOperation::NonBlockingLockExclusive).is_err());
            if !running {
                let _ = fs::remove_dir_all(e.path());
            }
        }
        for e in fs::read_dir(self.root.join("icons")).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() > 86400);
            if old && !name.rsplit_once('.').is_some_and(|(n, _)| keep.iter().any(|k| k == n)) {
                let _ = fs::remove_file(e.path());
            }
        }
    }

    /// Its file goes to the Trash, so it can come back.
    pub fn remove(&self, id: &str) -> Result<()> {
        let c = self.current(id).ok_or_else(|| Problem::new(format!("{id} is not installed."), "Look at `satchel-run --list`."))?;
        self.change_state(id, |s| s.leaving = true)?;
        let done = Command::new("gio").arg("trash").arg("--").arg(&c.file).status().is_ok_and(|s| s.success());
        if !done {
            self.change_state(id, |s| s.leaving = false)?;
            return Err(Problem::new("The app could not be moved to the Trash.", "Take its file out of the Satchels folder by hand."));
        }
        self.sync().map(drop)
    }

    /// Where in the Trash a file is that was in the Satchels folder: the file and its note.
    pub fn in_trash(&self, file: &Path) -> Option<(PathBuf, PathBuf)> {
        let trash = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))?.join("Trash");
        let mut found: Vec<(String, PathBuf, PathBuf)> = fs::read_dir(trash.join("info")).ok()?.flatten().filter_map(|e| {
            let note = e.path();
            let text = fs::read_to_string(&note).ok()?;
            let get = |k: &str| text.lines().find_map(|l| l.strip_prefix(k));
            if unescape(get("Path=")?) != std::os::unix::ffi::OsStrExt::as_bytes(file.as_os_str()) {
                return None;
            }
            let there = trash.join("files").join(note.file_stem()?);
            there.is_file().then(|| (get("DeletionDate=").unwrap_or_default().to_owned(), there, note))
        }).collect();
        found.sort();
        found.pop().map(|f| (f.1, f.2))
    }

    /// Forgets an app that is no longer installed: its data, answers and key.
    pub fn forget(&self, id: &str) -> Result<()> {
        satchel_format::check_id(id)?;
        let _lock = self.lock()?;
        if self.current(id).is_some() {
            return Err(Problem::new("This app is still in the Satchels folder.", "Take it out of the folder first."));
        }
        for p in [self.root.join("data").join(id), self.root.join(format!("state/{id}.json"))] {
            let r = if p.is_dir() { fs::remove_dir_all(&p) } else { fs::remove_file(&p) };
            match r {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(io(p.display(), e)),
                _ => {}
            }
        }
        Ok(())
    }
}

/// What the system calls files with these endings, for a launcher entry.
fn kinds(endings: &[String]) -> String {
    if endings.is_empty() {
        return String::new();
    }
    let globs = fs::read_to_string("/usr/share/mime/globs2").unwrap_or_default();
    let mut found = Vec::new();
    for e in endings {
        let pattern = format!("*.{e}");
        // Lines are "weight:type:pattern", the likeliest first.
        if let Some(k) = globs.lines().filter(|l| !l.starts_with('#')).find_map(|l| { let mut p = l.splitn(3, ':').skip(1); let k = p.next()?; (p.next()? == pattern).then_some(k) }) {
            if !found.contains(&k) {
                found.push(k);
            }
        }
    }
    found.iter().map(|k| format!("{k};")).collect()
}

/// A text as gdbus reads it on its command line.
fn quoted(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => o.extend(['\\', c]),
            '\n' => o.push_str("\\n"),
            _ => o.push(c),
        }
    }
    o + "\""
}

fn uri(p: &Path) -> String {
    let plain = |b: &u8| b.is_ascii_alphanumeric() || b"/-._~@".contains(b);
    p.as_os_str().as_encoded_bytes().iter().fold("file://".into(), |s, b| if plain(b) { s + &(*b as char).to_string() } else { format!("{s}%{b:02X}") })
}

/// A notification from MAN itself, or from an app the user allowed.
pub fn notify(app: &str, icon: Option<&Path>, title: &str, body: &str) {
    let clean = |s: &str, n: usize| -> String { s.chars().filter(|c| !c.is_control() || *c == '\n').take(n).collect() };
    let body = clean(body, 500).replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let icon = icon.map(|i| i.to_string_lossy().into_owned()).unwrap_or_else(|| "satchel-app".into());
    let _ = Command::new("gdbus")
        .args(["call", "--session", "--dest", "org.freedesktop.Notifications", "--object-path", "/org/freedesktop/Notifications", "--method", "org.freedesktop.Notifications.Notify"])
        .args([quoted(app), "uint32 0".into(), quoted(&icon), quoted(&clean(title, 100)), quoted(&body), "@as []".into(), "@a{sv} {}".into(), "int32 -1".into()])
        .stdout(std::process::Stdio::null())
        .status();
}
