//! The list of apps, the pictures, what is installed, and getting an app.
use satchel_format::{Opened, Problem, Result};
use satchel_store::{client, newer, sha256, unhex, unseal, App, Catalog, Picture, SigningKey, Stars};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// The public half of the key the list of apps is signed with. The other half never leaves
/// the computer of the store's owner.
const OWNER: &str = include_str!("../data/owner.pub");
const LIST: &str = "https://raw.githubusercontent.com/MANCorporation/satchel-store/main";
const FILES: &str = "https://github.com/MANCorporation/satchel-store/releases/download/apps";
const MAX_LIST: u64 = 32 << 20;
const MAX_PICTURE: u64 = 8 << 20;

/// SATCHEL_STORE_FILES names another place, for trying things out. The signature counts there too.
fn place(usual: &str) -> String {
    std::env::var("SATCHEL_STORE_FILES").ok().filter(|p| !p.is_empty()).unwrap_or_else(|| usual.into())
}

fn home(var: &str, usual: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(usual))
}

fn cache() -> PathBuf {
    home("XDG_CACHE_HOME", ".cache").join("satchel-store")
}

fn failed(e: impl std::fmt::Display) -> Problem {
    Problem::new("The Satchel Store cannot be reached.", format!("Check the internet connection and try again ({e})."))
}

fn disk(e: std::io::Error) -> Problem {
    Problem::new("The app could not be saved.", format!("Check that the disk is not full ({e})."))
}

fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let part = path.with_extension(format!("part{}-{:?}", std::process::id(), std::thread::current().id()));
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(&part, bytes)?;
    fs::rename(&part, path)
}

fn agent(seconds: u64) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(15))).timeout_global(Some(Duration::from_secs(seconds))).user_agent("satchel-store").build().into()
}

fn load(url: &str, max: u64) -> Result<Vec<u8>> {
    agent(60).get(url).call().map_err(failed)?.body_mut().with_config().limit(max).read_to_vec().map_err(failed)
}

fn read_list(bytes: &[u8]) -> Result<Catalog> {
    let (c, key) = unseal::<Catalog>(bytes)?;
    if Some(key) != unhex(OWNER.trim()) {
        return Err(Problem::new("The list of apps was not signed by MAN Corporation.", "Try again later. Nothing was changed."));
    }
    Ok(c)
}

/// The list as it was last seen.
pub fn known_list() -> Option<Catalog> {
    read_list(&fs::read(cache().join("catalog.json")).ok()?).ok()
}

/// The newest list. An older one than was already seen is not taken.
pub fn new_list() -> Result<Catalog> {
    let bytes = load(&format!("{}/catalog.json", place(LIST)), MAX_LIST)?;
    let new = read_list(&bytes)?;
    match known_list() {
        Some(old) if old.serial > new.serial => Ok(old),
        _ => {
            let _ = write(&cache().join("catalog.json"), &bytes);
            Ok(new)
        }
    }
}

/// A picture's file on this computer.
pub fn picture(p: &Picture) -> Result<PathBuf> {
    let file = cache().join("pictures").join(&p.sha256);
    if !file.exists() {
        let bytes = load(&format!("{}/{}", place(LIST), p.path), MAX_PICTURE)?;
        if sha256(&bytes) != p.sha256 {
            return Err(failed("a picture was changed on the way"));
        }
        write(&file, &bytes).map_err(disk)?;
    }
    Ok(file)
}

/// Pictures no app has any more.
pub fn tidy(c: &Catalog) {
    let wanted: std::collections::HashSet<&str> = c.apps.iter().flat_map(|a| a.shots.iter().chain([&a.icon])).map(|p| p.sha256.as_str()).collect();
    for e in fs::read_dir(cache().join("pictures")).into_iter().flatten().flatten() {
        if !wanted.contains(&*e.file_name().to_string_lossy()) {
            let _ = fs::remove_file(e.path());
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Installed {
    pub id: String,
    pub manifest: satchel_format::Manifest,
    pub state: State,
    #[serde(default)]
    pub icon: Option<PathBuf>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct State {
    #[serde(default)]
    pub key: String,
}

fn runtime() -> std::ffi::OsString {
    std::env::var_os("SATCHEL_RUN").unwrap_or_else(|| "satchel-run".into())
}

pub fn installed() -> BTreeMap<String, Installed> {
    let Ok(o) = Command::new(runtime()).arg("--list").output() else { return BTreeMap::new() };
    let all: Vec<serde_json::Value> = serde_json::from_slice(&o.stdout).unwrap_or_default();
    all.into_iter().filter_map(|v| serde_json::from_value::<Installed>(v).ok()).map(|i| (i.id.clone(), i)).collect()
}

/// Is the store's app newer than this one, and from the same developer?
pub fn has_update(a: &App, i: &Installed) -> bool {
    i.state.key == a.developer && a.here().is_some_and(|b| newer(&b.version, &i.manifest.version))
}

pub fn fits(a: &App) -> bool {
    a.here().is_some()
}

/// Downloads an app, makes sure it is the one that was looked at, and adds it.
pub fn get(a: &App, tell: impl Fn(f64)) -> Result<()> {
    // The file for this computer's processor, and no other.
    let b = a.here().ok_or_else(|| Problem::new("This app was not made for this computer's processor.", ""))?;
    let folder = cache().join("getting");
    fs::create_dir_all(&folder).map_err(disk)?;
    let file = folder.join(format!("{}-{}.satch", a.id, std::process::id()));
    let done = (|| {
        let mut r = agent(3600).get(format!("{}/{}", place(FILES), b.file)).call().map_err(failed)?;
        let mut from = r.body_mut().as_reader().take(b.app.size + 1);
        let mut to = fs::File::create(&file).map_err(disk)?;
        let (mut buf, mut n) = (vec![0u8; 1 << 16], 0u64);
        loop {
            let got = from.read(&mut buf).map_err(failed)?;
            if got == 0 {
                break;
            }
            to.write_all(&buf[..got]).map_err(disk)?;
            n += got as u64;
            tell(n as f64 / b.app.size.max(1) as f64);
        }
        to.sync_all().map_err(disk)?;
        let wrong = || Problem::new("The download is not the app that was approved.", "Nothing was installed. Try again later.");
        if sha256(&fs::read(&file).map_err(disk)?) != b.app.sha256 {
            return Err(wrong());
        }
        let o = Opened::open(&file)?;
        let m = &o.header.manifest;
        if satchel_store::hex(&o.key) != a.developer || m.id != a.id || m.version != b.version {
            return Err(wrong());
        }
        let r = Command::new(runtime()).arg("--store").arg(&file).output().map_err(|_| Problem::new("MAN’s Satchel support is missing.", "Update MAN."))?;
        if r.status.success() {
            return Ok(());
        }
        let said = String::from_utf8_lossy(&r.stderr).trim().trim_start_matches("satchel: ").to_owned();
        Err(Problem::new(if said.is_empty() { "The app could not be added.".into() } else { said }, ""))
    })();
    let _ = fs::remove_file(&file);
    done
}

/// `token` is the desktop's word that the user asked for the window: it comes to the front.
pub fn open(id: &str, token: Option<String>) {
    let mut c = Command::new(runtime());
    c.arg(id);
    if let Some(t) = token {
        c.env("XDG_ACTIVATION_TOKEN", &t).env("DESKTOP_STARTUP_ID", t);
    }
    if let Ok(mut c) = c.spawn() {
        std::thread::spawn(move || c.wait());
    }
}

pub fn remove(id: &str) -> bool {
    Command::new(runtime()).args(["--remove", id, "--yes"]).status().is_ok_and(|s| s.success())
}

/// This computer's own key for stars and feedback. It says nothing about who uses it.
pub fn voice() -> Result<SigningKey> {
    satchel_format::load_or_create_key(&home("XDG_DATA_HOME", ".local/share").join("satchel/voice.key"))
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Notes {
    pub by_hand: bool,
    pub name: String,
    /// What this computer said about apps: stars and words.
    pub said: BTreeMap<String, (u8, String)>,
    /// Withdrawn apps the user was told about.
    pub told: Vec<String>,
}

fn notes_file() -> PathBuf {
    home("XDG_DATA_HOME", ".local/share").join("satchel/store.json")
}

pub fn notes() -> Notes {
    fs::read(notes_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn change_notes(f: impl FnOnce(&mut Notes)) {
    let mut n = notes();
    f(&mut n);
    if let Err(e) = write(&notes_file(), &serde_json::to_vec_pretty(&n).unwrap()) {
        eprintln!("satchel-store: {e}");
    }
}

pub fn stars() -> BTreeMap<String, Stars> {
    let file = cache().join("stars.json");
    match client::stars() {
        Ok(s) => {
            let _ = write(&file, &serde_json::to_vec(&s).unwrap());
            s
        }
        // The server may be off; the apps are still there.
        Err(_) => fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(),
    }
}
