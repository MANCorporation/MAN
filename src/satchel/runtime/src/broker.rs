//! Answers the app's wishes from outside the sandbox. One JSON line in, one
//! out; a chosen file comes along as an open handle, never as a path.
use crate::store::{notify, Store};
use rustix::net::{sendmsg, SendAncillaryBuffer, SendAncillaryMessage, SendFlags};
use satchel_format::{Manifest, Problem};
use serde::Deserialize;
use serde_json::{json, Value};
use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, IoSlice, Read, Write};
use std::os::fd::AsFd;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MAX_LINE: u64 = 64 << 10;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    Internet,
    Notifications,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Answer {
    Allowed,
    Denied,
    Unasked,
    Undeclared,
}

#[derive(Deserialize)]
#[serde(tag = "call", rename_all = "snake_case", deny_unknown_fields)]
enum Call {
    Status { what: What },
    Request { what: What },
    Notify { title: String, #[serde(default)] body: String },
    OpenUrl { url: String },
    OpenFile { #[serde(default)] types: Vec<String> },
    SaveFile { name: String },
    Look {},
}

pub struct Broker {
    pub manifest: Manifest,
    pub store: Store,
    pub icon: Option<PathBuf>,
    pub ask: PathBuf,
    /// One question at a time, and when the last one was closed.
    window: Mutex<Option<Instant>>,
    last_note: Mutex<Vec<Instant>>,
}

impl Broker {
    pub fn new(manifest: Manifest, store: Store, icon: Option<PathBuf>, ask: PathBuf) -> Self {
        Self { manifest, store, icon, ask, window: Mutex::new(None), last_note: Mutex::default() }
    }

    fn reason(&self, what: What) -> Option<&str> {
        let p = &self.manifest.permissions;
        match what {
            What::Internet => p.internet.as_ref().map(|i| i.reason.as_str()),
            What::Notifications => p.notifications.as_ref().map(|n| n.reason.as_str()),
        }
    }

    /// Read again every time, so a change in Settings counts at once.
    pub fn status(&self, what: What) -> Answer {
        if self.reason(what).is_none() {
            return Answer::Undeclared;
        }
        let s = self.store.state(&self.manifest.id);
        match match what {
            What::Internet => s.internet,
            What::Notifications => s.notifications,
        } {
            Some(true) => Answer::Allowed,
            Some(false) => Answer::Denied,
            None => Answer::Unasked,
        }
    }

    pub fn request(&self, what: What) -> Answer {
        let now = self.status(what);
        if now != Answer::Unasked {
            return now;
        }
        let mut window = self.window.lock().unwrap();
        // Several connections may have waited for the same answer.
        let now = self.status(what);
        if now != Answer::Unasked {
            return now;
        }
        let kind = match what {
            What::Internet => "internet",
            What::Notifications => "notifications",
        };
        let said = self.window(&mut window, &["permission", kind, self.reason(what).unwrap_or_default()]);
        let Some(yes) = said.map(|s| s == b"allow") else { return Answer::Denied };
        let saved = self.store.change_state(&self.manifest.id, |s| match what {
            What::Internet => s.internet = Some(yes),
            What::Notifications => s.notifications = Some(yes),
        });
        if let Err(p) = saved {
            eprintln!("satchel: the answer was not saved: {p}");
        }
        if yes { Answer::Allowed } else { Answer::Denied }
    }

    /// Shows one of MAN's own windows; its answer, or None if it was closed.
    fn window(&self, last: &mut Option<Instant>, args: &[&str]) -> Option<Vec<u8>> {
        // An app that asks again and again must not lock the user in windows.
        if let Some(t) = *last {
            std::thread::sleep(Duration::from_millis(700).saturating_sub(t.elapsed()));
        }
        let out = Command::new(&self.ask)
            .args(args)
            .env("SATCHEL_ASK_NAME", &self.manifest.name)
            .env("SATCHEL_ASK_DEVELOPER", &self.manifest.developer)
            .env("SATCHEL_ASK_ICON", self.icon.clone().unwrap_or_default())
            .stdin(Stdio::null())
            .stderr(Stdio::inherit())
            .output();
        *last = Some(Instant::now());
        out.ok().filter(|o| o.status.success()).map(|o| o.stdout)
    }

    /// The first time an app is opened: who made it.
    pub fn first_open(&self, key: &str) -> bool {
        self.window(&mut self.window.lock().unwrap(), &["first", key]).is_some_and(|a| a == b"allow")
    }

    fn may_notify(&self) -> bool {
        let mut v = self.last_note.lock().unwrap();
        v.retain(|t| t.elapsed() < Duration::from_secs(60));
        let ok = v.len() < 10;
        if ok {
            v.push(Instant::now());
        }
        ok
    }

    fn answer(&self, call: Call) -> Result<(Value, Option<File>), Problem> {
        let word = |a: Answer| match a {
            Answer::Allowed => "allowed",
            Answer::Denied => "denied",
            Answer::Unasked => "unasked",
            Answer::Undeclared => "undeclared",
        };
        let name = |p: &PathBuf| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let failed = |e: std::io::Error| Problem::new(format!("The file could not be opened: {e}"), "Choose another file.");
        Ok(match call {
            Call::Status { what } => (json!(word(self.status(what))), None),
            Call::Request { what } => (json!(word(self.request(what))), None),
            Call::Notify { title, body } => {
                match self.request(What::Notifications) {
                    Answer::Allowed => {}
                    Answer::Undeclared => return Err(Problem::new("The app does not list notifications.", "Add [permissions.notifications] with a reason to satchel.toml.")),
                    _ => return Ok((json!(false), None)),
                }
                if !self.may_notify() {
                    return Err(Problem::new("Too many notifications.", "Send at most 10 in a minute."));
                }
                notify(&self.manifest.name, self.icon.as_deref(), &title, &body);
                (json!(true), None)
            }
            Call::OpenUrl { url } => {
                let web = url.starts_with("https://") || url.starts_with("http://");
                if !web || url.len() > 2000 || !url.bytes().all(|b| b.is_ascii_graphic()) {
                    return Err(Problem::new("Only web pages can be opened.", "Use an address starting with https:// and encode special characters."));
                }
                // An address can carry data out, so the user sees it first.
                let yes = self.window(&mut self.window.lock().unwrap(), &["url", &url]).is_some_and(|a| a == b"allow");
                if yes {
                    let _ = Command::new("xdg-open").arg(&url).stdin(Stdio::null()).spawn();
                }
                (json!(yes), None)
            }
            Call::OpenFile { types } => {
                if types.len() > 50 || !types.iter().all(|t| !t.is_empty() && t.len() < 20 && t.bytes().all(|b| b.is_ascii_alphanumeric())) {
                    return Err(Problem::new("The file types are not valid.", "Use endings without a dot, like [\"png\", \"jpg\"]."));
                }
                let chosen = self.window(&mut self.window.lock().unwrap(), &["open", &types.join(",")]);
                let Some(path) = chosen.filter(|c| !c.is_empty()).map(|c| PathBuf::from(OsString::from_vec(c))) else { return Ok((Value::Null, None)) };
                let f = OpenOptions::new().read(true).custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32).open(&path).map_err(failed)?;
                if !f.metadata().map_err(failed)?.is_file() {
                    return Err(Problem::new("This is not a file.", "Choose a file."));
                }
                (json!(name(&path)), Some(f))
            }
            Call::SaveFile { name: wish } => {
                let wish: String = wish.chars().filter(|c| !c.is_control() && *c != '/').take(100).collect();
                let chosen = self.window(&mut self.window.lock().unwrap(), &["save", wish.trim_start_matches('.')]);
                let Some(path) = chosen.filter(|c| !c.is_empty()).map(|c| PathBuf::from(OsString::from_vec(c))) else { return Ok((Value::Null, None)) };
                let f = OpenOptions::new().write(true).create(true).truncate(true).open(&path).map_err(failed)?;
                (json!(name(&path)), Some(f))
            }
            Call::Look {} => {
                let get = |k: &str| {
                    let o = Command::new("gsettings").args(["get", "org.gnome.desktop.interface", k]).stderr(Stdio::null()).output();
                    o.map(|o| String::from_utf8_lossy(&o.stdout).trim().trim_matches('\'').to_owned()).unwrap_or_default()
                };
                (json!({ "dark": get("color-scheme") == "prefer-dark", "accent": get("accent-color") }), None)
            }
        })
    }

    fn serve(&self, client: UnixStream) {
        let mut r = BufReader::new(client.try_clone().expect("socket"));
        loop {
            let mut line = Vec::new();
            match (&mut r).take(MAX_LINE).read_until(b'\n', &mut line) {
                Ok(n) if n > 0 && line.ends_with(b"\n") => {}
                _ => return,
            }
            let answer = serde_json::from_slice(&line)
                .map_err(|e| Problem::new(format!("The system did not understand the app: {e}"), "Update the Satchel SDK."))
                .and_then(|c| self.answer(c));
            let (reply, file) = match answer {
                Ok((v, f)) => (json!({ "ok": v }), f),
                Err(p) => (json!({ "error": p.message, "fix": p.fix }), None),
            };
            let bytes = format!("{reply}\n").into_bytes();
            let sent = match &file {
                None => (&client).write_all(&bytes).is_ok(),
                Some(f) => {
                    let fds = [f.as_fd()];
                    let mut space = [std::mem::MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
                    let mut extra = SendAncillaryBuffer::new(&mut space);
                    extra.push(SendAncillaryMessage::ScmRights(&fds));
                    match sendmsg(&client, &[IoSlice::new(&bytes)], &mut extra, SendFlags::NOSIGNAL) {
                        Ok(n) => (&client).write_all(&bytes[n..]).is_ok(),
                        Err(_) => false,
                    }
                }
            };
            if !sent {
                return;
            }
        }
    }

    pub fn listen(self: Arc<Self>, listener: UnixListener) {
        let slots = Arc::new(());
        for client in listener.incoming().flatten() {
            if Arc::strong_count(&slots) > 32 {
                continue;
            }
            let (me, slot) = (self.clone(), slots.clone());
            std::thread::spawn(move || {
                me.serve(client);
                drop(slot);
            });
        }
    }
}
