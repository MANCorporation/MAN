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
    file: PathBuf,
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
    #[serde(default = "yes")]
    pub sandbox: bool,
}

fn yes() -> bool {
    true
}

impl Default for State {
    fn default() -> Self {
        Self { key: String::new(), opened: false, internet: None, notifications: None, sandbox: true }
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

    fn same_file(&self, c: &Current) -> bool {
        fs::metadata(&c.file).is_ok_and(|m| m.len() == c.size && m.mtime_nsec() + m.mtime() * 1_000_000_000 == c.mtime)
    }

    fn install(&self, id: &str, path: &Path, opened: Opened) -> Result<()> {
        let key = hex(&opened.key);
        let state = self.state(id);
        if !state.key.is_empty() && state.key != key {
            return Err(Problem::new(
                "This app comes from a different developer than the one you had.",
                "Only use it if you trust the new developer: first delete the old app's data in Settings.",
            ));
        }
        if !opened.has_program(ARCH) {
            return Err(Problem::new("This app was not made for this computer's processor.", format!("Ask its developer for a version for {ARCH}.")));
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
        self.change_locked(id, |s| s.key = key)?;
        write_whole(&self.root.join(format!("apps/{id}.json")), &serde_json::to_vec_pretty(&current).unwrap())?;
        self.write_launcher(id, &current)
    }

    fn launcher(&self, id: &str) -> PathBuf {
        self.launchers.join(format!("satchel-{id}.desktop"))
    }

    pub fn icon(&self, c: &Current) -> Option<PathBuf> {
        ["icon.svg", "icon.png"].iter().map(|i| self.app_dir(c).join(i)).find(|p| p.exists())
    }

    fn write_launcher(&self, id: &str, c: &Current) -> Result<()> {
        fs::create_dir_all(&self.launchers).map_err(|e| io(self.launchers.display(), e))?;
        let esc = |s: &str| s.replace('\\', "\\\\");
        let m = &c.manifest;
        let keywords: String = m.keywords.iter().map(|k| format!("{};", esc(k).replace(';', "\\;"))).collect();
        let icon = self.icon(c).map(|p| esc(&p.to_string_lossy())).unwrap_or_else(|| "application-x-executable".into());
        let text = format!(
            "[Desktop Entry]\nType=Application\nName={}\nComment={}\nExec=satchel-run {id}\nIcon={icon}\nKeywords={keywords}\nStartupWMClass={id}\nX-Satchel={id}\n",
            esc(&m.name),
            esc(&m.summary)
        );
        write_whole(&self.launcher(id), text.as_bytes())
    }

    /// Unpacked apps that are no longer current and not running.
    fn clean(&self) {
        let keep: Vec<String> = self.all().into_values().map(|c| c.dir).collect();
        let Ok(dir) = fs::read_dir(self.root.join("apps")) else { return };
        for e in dir.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.contains('@') || keep.contains(&name) {
                continue;
            }
            let running = File::open(e.path().join(".use")).is_ok_and(|f| flock(&f, FlockOperation::NonBlockingLockExclusive).is_err());
            if !running {
                let _ = fs::remove_dir_all(e.path());
            }
        }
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

/// A notification from MAN itself, or from an app the user allowed.
pub fn notify(app: &str, icon: Option<&Path>, title: &str, body: &str) {
    let clean = |s: &str, n: usize| -> String { s.chars().filter(|c| !c.is_control() || *c == '\n').take(n).collect() };
    let body = clean(body, 500).replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mut c = Command::new("notify-send");
    c.arg(format!("--app-name={app}"));
    if let Some(i) = icon {
        c.arg("--icon").arg(i);
    }
    let _ = c.arg("--").arg(clean(title, 100)).arg(body).status();
}
