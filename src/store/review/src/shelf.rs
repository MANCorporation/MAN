//! The store's repository on this computer: the signed list, the icons and pictures. The apps
//! themselves are files of the release "apps" on GitHub.
use gtk::gdk_pixbuf::{InterpType, Pixbuf};
use gtk::{gio, glib};
use satchel_format::{Opened, Problem, Result};
use satchel_store::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const REPO: &str = "MANCorporation/satchel-store";

pub struct Shelf {
    pub folder: PathBuf,
    pub key: SigningKey,
    /// Only on this computer: for tests.
    pub local: bool,
}

fn failed(what: impl std::fmt::Display) -> impl Fn(std::io::Error) -> Problem {
    move |e| Problem::new(format!("{what}: {e}"), "Check the disk and try again.")
}

/// Runs a program; what it complained about becomes the problem.
fn run(dir: &Path, program: &str, args: &[&str]) -> Result<String> {
    let o = Command::new(program).args(args).current_dir(dir).output().map_err(failed(program))?;
    if o.status.success() {
        return Ok(String::from_utf8_lossy(&o.stdout).trim().to_owned());
    }
    Err(Problem::new(format!("{program} {}: {}", args.first().unwrap_or(&""), String::from_utf8_lossy(&o.stderr).trim()), "Check the internet connection and that you are signed in to GitHub (gh auth status)."))
}

fn decode(bytes: &[u8], svg_size: i32) -> Result<Pixbuf> {
    let bad = |e: glib::Error| Problem::new(format!("A picture cannot be read: {}", e.message()), "Refuse the app and ask for a proper picture.");
    let s = gio::MemoryInputStream::from_bytes(&glib::Bytes::from(bytes));
    if picture_kind(bytes).is_none() {
        return Pixbuf::from_stream_at_scale(&s, svg_size, svg_size, true, gio::Cancellable::NONE).map_err(bad);
    }
    Pixbuf::from_stream(&s, gio::Cancellable::NONE).map_err(bad)
}

/// Drawn anew: what was hidden in the file besides the picture is gone, and it is not
/// bigger than the store shows it.
fn redraw(bytes: &[u8], width: i32, height: i32) -> Result<(Vec<u8>, &'static str, i32, i32)> {
    let p = decode(bytes, height)?;
    let s = (width as f64 / p.width() as f64).min(height as f64 / p.height() as f64).min(1.0);
    let (w, h) = (((p.width() as f64 * s).round() as i32).max(1), ((p.height() as f64 * s).round() as i32).max(1));
    let p = if s < 1.0 { p.scale_simple(w, h, InterpType::Hyper).ok_or_else(|| Problem::new("Out of memory.", "Close other apps."))? } else { p };
    let save = |kind: &str, o: &[(&str, &str)]| p.save_to_bufferv(kind, o).map_err(|e| Problem::new(e.message().to_owned(), "Try again."));
    let png = save("png", &[("compression", "9")])?;
    if png.len() > 1_500_000 && !p.has_alpha() {
        return Ok((save("jpeg", &[("quality", "92")])?, "jpg", w, h));
    }
    Ok((png, "png", w, h))
}

impl Shelf {
    /// The repository beside the other projects; fetched the first time.
    pub fn open() -> Result<Self> {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let key = std::env::var_os("SATCHEL_STORE_KEY").map_or(home.join(".config/satchel/store.key"), PathBuf::from);
        if !key.exists() {
            return Err(Problem::new("The key of the store is missing.", format!("Put it back from your copy, to {}.", key.display())));
        }
        let key = satchel_format::load_or_create_key(&key)?;
        if let Some(folder) = std::env::var_os("SATCHEL_STORE_FOLDER").map(PathBuf::from) {
            fs::create_dir_all(&folder).map_err(failed("The folder of the store"))?;
            return Ok(Self { folder, key, local: true });
        }
        let folder = home.join("Documents/satchel-store");
        if folder.join(".git").exists() {
            run(&folder, "git", &["pull", "--ff-only", "-q"])?;
        } else {
            run(&home, "gh", &["repo", "clone", REPO, &folder.to_string_lossy()])?;
        }
        Ok(Self { folder, key, local: false })
    }

    pub fn list(&self) -> Result<Catalog> {
        match fs::read(self.folder.join("catalog.json")) {
            Ok(b) => {
                let (c, key) = unseal::<Catalog>(&b)?;
                if key != self.key.verifying_key().to_bytes() {
                    return Err(Problem::new("The list was signed with another key.", "Somebody else changed it. Do not go on before you know who."));
                }
                Ok(c)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Catalog::default()),
            Err(e) => Err(failed("catalog.json")(e)),
        }
    }

    /// Signs the list and puts it online.
    pub fn save(&self, mut c: Catalog, what: &str) -> Result<Catalog> {
        c.serial += 1;
        c.time = now();
        let part = self.folder.join("catalog.json.part");
        fs::write(&part, seal(&c, &self.key)?).and_then(|_| fs::rename(&part, self.folder.join("catalog.json"))).map_err(failed("catalog.json"))?;
        if !self.local {
            run(&self.folder, "git", &["add", "-A", "catalog.json", "apps"])?;
            run(&self.folder, "git", &["commit", "-q", "-m", what])?;
            run(&self.folder, "git", &["push", "-q"])?;
        }
        Ok(c)
    }

    fn put(&self, id: &str, bytes: &[u8], kind: &str, w: i32, h: i32) -> Result<Picture> {
        let hash = sha256(bytes);
        let path = format!("apps/{id}/{}.{kind}", &hash[..16]);
        let to = self.folder.join(&path);
        fs::create_dir_all(to.parent().unwrap()).and_then(|_| fs::write(&to, bytes)).map_err(failed(&path))?;
        Ok(Picture { path, sha256: hash, width: w as u32, height: h as u32 })
    }

    /// Into the store with it.
    pub fn publish(&self, p: &Parcel) -> Result<Catalog> {
        let mut c = self.list()?;
        let (id, key) = (&p.listing.id, hex(&p.key));
        let old = c.app(id).cloned();
        if let Some(o) = &old {
            if o.developer != key {
                return Err(Problem::new("This app is in the store from another developer.", "Refuse it."));
            }
        }
        let checked = Checked::new(p)?;
        let m = &checked.header.manifest;
        let made_for: Vec<&str> = PROCESSORS.into_iter().filter(|a| checked.header.files.iter().any(|f| f.path == format!("bin/{a}/app"))).collect();
        if let Some(o) = old.as_ref().filter(|o| !o.takes(&m.version, &made_for)) {
            return Err(Problem::new(format!("Version {} is in the store already.", o.version), "Refuse it, or do nothing."));
        }
        let folder = self.folder.join("apps").join(id);
        let _ = fs::remove_dir_all(&folder);
        let (bytes, kind, w, h) = redraw(&checked.icon, 384, 384)?;
        let icon = self.put(id, &bytes, kind, w, h)?;
        let mut shots = Vec::new();
        for s in &p.shots {
            let (bytes, kind, w, h) = redraw(s, 1920, 1200)?;
            shots.push(self.put(id, &bytes, kind, w, h)?);
        }
        let file = format!("{id}-{}-{}.satch", m.version, made_for.join("-"));
        if self.local {
            fs::write(self.folder.join(&file), &p.app).map_err(failed(&file))?;
        } else {
            let at = std::env::temp_dir().join(format!("satchel-review-{}", std::process::id()));
            fs::create_dir_all(&at).and_then(|_| fs::write(at.join(&file), &p.app)).map_err(failed(&file))?;
            if run(&self.folder, "gh", &["release", "view", "apps", "-R", REPO]).is_err() {
                run(&self.folder, "gh", &["release", "create", "apps", "-R", REPO, "--title", "Apps", "--notes", "The files of the Satchel Store. Get them with the store in MAN."])?;
            }
            let up = run(&self.folder, "gh", &["release", "upload", "apps", "-R", REPO, "--clobber", &at.join(&file).to_string_lossy()]);
            let _ = fs::remove_dir_all(&at);
            up?;
        }
        let mut builds = old.as_ref().map(|o| o.builds.clone()).unwrap_or_default();
        for a in &made_for {
            builds.insert(a.to_string(), Build { version: m.version.clone(), file: file.clone(), app: p.listing.app.clone() });
        }
        let d = c.developers.entry(key.clone()).or_default();
        if !d.known {
            d.name = m.developer.clone();
        }
        let app = App {
            id: id.clone(), name: m.name.clone(), developer: key, version: m.version.clone(), summary: m.summary.clone(), description: p.listing.description.clone(), news: p.listing.news.clone(), category: m.category.clone(), keywords: m.keywords.clone(), website: m.website.clone(), permissions: m.permissions.clone(), builds, icon, shots, first: old.as_ref().map_or(now(), |o| o.first), updated: now(),
        };
        c.apps.retain(|a| a.id != *id);
        c.apps.push(app);
        c.withdrawn.remove(id);
        self.save(c, &format!("{} {} ({})", m.name, m.version, processor_names(made_for)))
    }

    /// Out of the store; with `why` everybody who has it is warned.
    pub fn take_out(&self, id: &str, why: Option<&str>) -> Result<Catalog> {
        let mut c = self.list()?;
        let name = c.app(id).map(|a| a.name.clone()).unwrap_or_default();
        c.apps.retain(|a| a.id != id);
        c.front.banners.retain(|b| b.app != id);
        c.front.shelves.iter_mut().for_each(|s| s.apps.retain(|a| a != id));
        c.developers.retain(|k, d| d.known || c.apps.iter().any(|a| a.developer == *k));
        if let Some(w) = why {
            c.withdrawn.insert(id.into(), w.into());
        }
        let _ = fs::remove_dir_all(self.folder.join("apps").join(id));
        self.save(c, &format!("{name} is no longer in the store"))
    }
}

/// An app that was unpacked and checked, every file of it.
pub struct Checked {
    pub header: satchel_format::Header,
    pub icon: Vec<u8>,
    /// Laid out as `satchel-run --dev` opens it.
    pub folder: PathBuf,
}

impl Drop for Checked {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.folder.parent().unwrap());
    }
}

impl Checked {
    pub fn new(p: &Parcel) -> Result<Self> {
        let at = std::env::temp_dir().join(format!("satchel-check-{}", &hex(&random()?)[..16]));
        fs::create_dir_all(&at).map_err(failed("The folder for checking"))?;
        // From here on Drop cleans up.
        let mut me = Self { header: satchel_format::Header { manifest: satchel_format::Manifest::from_toml("id = \"a.b.c\"\nname = \"x\"\nversion = \"1\"\ndeveloper = \"x\"")?, files: vec![] }, icon: vec![], folder: at.join("app") };
        let file = at.join("app.satch");
        fs::write(&file, &p.app).map_err(failed("The app"))?;
        let o = Opened::open(&file)?;
        check_app(&o, &p.listing, &p.key)?;
        me.header = o.unpack(&me.folder, std::env::consts::ARCH)?;
        me.icon = ["icon.png", "icon.svg"].iter().find_map(|i| fs::read(me.folder.join(i)).ok()).unwrap_or_default();
        let toml = serde_json::to_value(&me.header.manifest).ok().and_then(|v| toml(&v)).unwrap_or_default();
        fs::write(me.folder.join("satchel.toml"), toml).map_err(failed("satchel.toml"))?;
        Ok(me)
    }

    /// What deserves a second look, the most important first.
    pub fn notes(&self, p: &Parcel, c: &Catalog) -> Vec<(bool, String)> {
        let m = &self.header.manifest;
        let mut n = Vec::new();
        let q = &m.permissions;
        if let Some(i) = &q.internet {
            n.push(if i.hosts.is_empty() { (true, format!("It may use every website: “{}”", i.reason)) } else { (false, format!("It may use {}: “{}”", i.hosts.join(", "), i.reason)) });
        }
        for (r, what) in [(&q.microphone, "the microphone"), (&q.camera, "the camera"), (&q.shortcuts, "keys that work everywhere")] {
            if let Some(r) = r {
                n.push((true, format!("It may ask for {what}: “{}”", r.reason)));
            }
        }
        if let Some(r) = &q.notifications {
            n.push((false, format!("It may send notifications: “{}”", r.reason)));
        }
        let plain = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
        for a in c.apps.iter().filter(|a| a.id != m.id && plain(&a.name) == plain(&m.name)) {
            n.push((true, format!("There is already an app called “{}” ({})", a.name, a.id)));
        }
        let key = hex(&p.key);
        match c.developers.get(&key) {
            Some(d) if d.name != m.developer => n.push((true, format!("The developer is called “{}” in the store, but “{}” here", d.name, m.developer))),
            Some(_) => {}
            None => n.push((false, "The first app of this developer".into())),
        }
        if c.developers.iter().any(|(k, d)| *k != key && plain(&d.name) == plain(&m.developer)) || (plain(&m.developer).contains("mancorporation") && !satchel_format::is_own(&p.key)) {
            n.push((true, format!("Another developer is called “{}” too. Is this one pretending?", m.developer)));
        }
        if let Some(a) = c.app(&m.id) {
            if a.permissions != m.permissions {
                n.push((true, format!("It asks for other things than version {}", a.version)));
            }
        }
        for f in &self.header.files {
            if f.path.starts_with("resources/") && fs::File::open(self.folder.join(&f.path)).is_ok_and(|mut f| { let mut b = [0; 4]; std::io::Read::read_exact(&mut f, &mut b).is_ok() && &b == b"\x7fELF" }) {
                n.push((true, format!("A program is hidden among the pictures: {}", f.path)));
            }
        }
        n.sort_by_key(|n| !n.0);
        n
    }

    /// The virus scanner's word, if there is one.
    pub fn scan(&self) -> Option<std::result::Result<(), String>> {
        let o = Command::new("clamscan").args(["-r", "--no-summary", "-i"]).arg(&self.folder).output().ok()?;
        match o.status.code() {
            Some(0) => Some(Ok(())),
            Some(1) => Some(Err(String::from_utf8_lossy(&o.stdout).trim().to_owned())),
            _ => None,
        }
    }
}

/// The manifest as satchel.toml, for opening the unpacked app.
fn toml(v: &serde_json::Value) -> Option<String> {
    fn write(o: &serde_json::Map<String, serde_json::Value>, path: &str, out: &mut String) {
        use serde_json::Value::*;
        let key = |k: &str| if path.is_empty() { k.to_owned() } else { format!("{path}.{k}") };
        for (k, v) in o.iter() {
            match v {
                Null | Object(_) => {}
                Array(a) if a.first().is_some_and(|x| x.is_object()) => {}
                v => *out += &format!("{k} = {v}\n"),
            }
        }
        for (k, v) in o.iter() {
            match v {
                Object(m) => {
                    *out += &format!("[{}]\n", key(k));
                    write(m, &key(k), out);
                }
                Array(a) if a.first().is_some_and(|x| x.is_object()) => {
                    for m in a.iter().filter_map(|x| x.as_object()) {
                        *out += &format!("[[{}]]\n", key(k));
                        write(m, &key(k), out);
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = String::new();
    write(v.as_object()?, "", &mut out);
    Some(out)
}
