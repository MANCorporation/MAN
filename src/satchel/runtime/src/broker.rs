//! Answers the app's wishes from outside the sandbox. One JSON line in, one
//! out; a chosen file comes along as an open handle, never as a path.
use crate::live::Live;
use crate::store::{notify, State, Store};
use crate::workshop;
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
    Microphone,
    Camera,
    Shortcuts,
    /// Asked before the app starts; without it such a tool is of no use.
    Developer,
}

impl What {
    fn name(self) -> &'static str {
        match self {
            What::Internet => "internet",
            What::Notifications => "notifications",
            What::Microphone => "microphone",
            What::Camera => "camera",
            What::Shortcuts => "shortcuts",
            What::Developer => "developer",
        }
    }
    /// The user's answer in the saved state.
    fn slot(self, s: &mut State) -> &mut Option<bool> {
        match self {
            What::Internet => &mut s.internet,
            What::Notifications => &mut s.notifications,
            What::Microphone => &mut s.microphone,
            What::Camera => &mut s.camera,
            What::Shortcuts => &mut s.shortcuts,
            What::Developer => &mut s.developer,
        }
    }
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
    /// Sound out: raw samples into the returned pipe. Hears nothing, so nobody is asked.
    Play { rate: u32, channels: u8 },
    Record { rate: u32, channels: u8 },
    Camera { width: u32, height: u32 },
    Bar { #[serde(default)] text: String, #[serde(default)] icon: String, #[serde(default)] color: String, #[serde(default)] progress: Option<f64> },
    BarClear {},
    Shortcuts {},
    Focus {},
    /// The next file the user opened with the app.
    NextFile {},
    DevelopRun { project: String },
    DevelopInstall { file: String },
    DevelopReveal { file: String },
    DevelopPlugins {},
    DevelopPlugin { id: String },
    /// From here on this connection only brings events.
    Events {},
}

pub struct Broker {
    pub manifest: Manifest,
    pub store: Store,
    pub icon: Option<PathBuf>,
    pub ask: PathBuf,
    /// One question at a time, and when the last one was closed.
    window: Mutex<Option<Instant>>,
    last_note: Mutex<Vec<Instant>>,
    pub live: Arc<Live>,
    media: Arc<()>,
}

const MAX_MEDIA: usize = 6;

impl Broker {
    pub fn new(manifest: Manifest, store: Store, icon: Option<PathBuf>, ask: PathBuf, live: Arc<Live>) -> Self {
        Self { manifest, store, icon, ask, window: Mutex::new(None), last_note: Mutex::default(), live, media: Arc::new(()) }
    }

    fn reason(&self, what: What) -> Option<&str> {
        let p = &self.manifest.permissions;
        match what {
            What::Internet => p.internet.as_ref().map(|i| i.reason.as_str()),
            What::Notifications => p.notifications.as_ref().map(|n| n.reason.as_str()),
            What::Microphone => p.microphone.as_ref().map(|n| n.reason.as_str()),
            What::Camera => p.camera.as_ref().map(|n| n.reason.as_str()),
            What::Shortcuts => p.shortcuts.as_ref().map(|n| n.reason.as_str()),
            What::Developer => p.developer.as_ref().map(|n| n.reason.as_str()),
        }
    }

    /// Read again every time, so a change in Settings counts at once.
    pub fn status(&self, what: What) -> Answer {
        if self.reason(what).is_none() {
            return Answer::Undeclared;
        }
        match *what.slot(&mut self.store.state(&self.manifest.id)) {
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
        let said = self.window(&mut window, &["permission", what.name(), self.reason(what).unwrap_or_default()]);
        let Some(yes) = said.map(|s| s == b"allow") else { return Answer::Denied };
        let saved = self.store.change_state(&self.manifest.id, |s| *what.slot(s) = Some(yes));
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

    /// Allowed, or None if the user said no; an error if satchel.toml does not list it.
    fn need(&self, what: What) -> Result<Option<()>, Problem> {
        match self.request(what) {
            Answer::Allowed => Ok(Some(())),
            Answer::Undeclared => Err(Problem::new(format!("The app does not list the permission `{}`.", what.name()), format!("Add [permissions.{}] with a reason to satchel.toml.", what.name()))),
            _ => Ok(None),
        }
    }

    /// Runs one of MAN's own sound or camera programs with a pipe to the app.
    fn media(&self, mut c: Command, from_app: bool) -> Result<File, Problem> {
        if Arc::strong_count(&self.media) > MAX_MEDIA {
            return Err(Problem::new("Too many sounds or pictures at once.", "Close one before opening another."));
        }
        let failed = |e: std::io::Error| Problem::new(format!("The device could not be opened: {e}"), "Check it in Settings.");
        let (read, write) = rustix::pipe::pipe_with(rustix::pipe::PipeFlags::CLOEXEC).map_err(|e| failed(e.into()))?;
        let (ours, theirs) = if from_app { (read, write) } else { (write, read) };
        c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        if from_app { c.stdin(ours) } else { c.stdout(ours) };
        let child = c.spawn().map_err(failed)?;
        // `c` still holds our end of the pipe; the program ends when the app closes its end.
        drop(c);
        let slot = self.media.clone();
        self.live.adopt(child, slot);
        Ok(theirs.into())
    }

    fn sound(&self, rate: u32, channels: u8, record: bool) -> Result<File, Problem> {
        if !(8000..=192_000).contains(&rate) || !(1..=2).contains(&channels) {
            return Err(Problem::new("This kind of sound is not possible.", "Use a rate from 8000 to 192000, and 1 or 2 channels."));
        }
        let mut c = Command::new("pw-cat");
        c.arg(if record { "--record" } else { "--playback" }).args(["--raw", "--format", "s16", "--latency", "40ms"]);
        c.arg(format!("--rate={rate}")).arg(format!("--channels={channels}"));
        c.arg("--properties").arg(json!({ "application.name": self.manifest.name, "media.name": self.manifest.name }).to_string()).arg("-");
        self.media(c, !record)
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
                if self.need(What::Notifications)?.is_none() {
                    return Ok((json!(false), None));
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
            Call::Look {} => (crate::live::look(), None),
            Call::Focus {} => (json!(crate::live::focus()), None),
            Call::Play { rate, channels } => (json!(true), Some(self.sound(rate, channels, false)?)),
            Call::Record { rate, channels } => match self.need(What::Microphone)? {
                Some(()) => (json!(true), Some(self.sound(rate, channels, true)?)),
                None => (Value::Null, None),
            },
            Call::Camera { width, height } => {
                if !(16..=1920).contains(&width) || !(16..=1080).contains(&height) || width % 4 != 0 || height % 2 != 0 {
                    return Err(Problem::new("This picture size is not possible.", "Use a common size, like 640 × 480 or 1280 × 720."));
                }
                match self.need(What::Camera)? {
                    Some(()) => {
                        let mut c = Command::new(self.ask.with_file_name("satchel-camera"));
                        c.args([width.to_string(), height.to_string()]);
                        (json!(true), Some(self.media(c, false)?))
                    }
                    None => (Value::Null, None),
                }
            }
            Call::Bar { text, icon, color, progress } => {
                let hex = color.len() == 7 && color.starts_with('#') && color[1..].bytes().all(|b| b.is_ascii_hexdigit());
                let named = icon.len() < 80 && icon.ends_with("-symbolic") && icon.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
                if !(color.is_empty() || hex) || !(icon.is_empty() || named) {
                    return Err(Problem::new("The pill's colour or icon is not valid.", "Use a colour like #26ea75 and an icon like alarm-symbolic."));
                }
                if !self.store.state(&self.manifest.id).bar {
                    return Ok((json!(false), None));
                }
                let text: String = text.chars().filter(|c| !c.is_control()).take(24).collect();
                self.live.pill(json!({ "text": text, "icon": icon, "color": color, "progress": progress.filter(|p| p.is_finite()).map(|p| p.clamp(0.0, 1.0)) }));
                (json!(true), None)
            }
            Call::BarClear {} => {
                self.live.pill(Value::Null);
                (json!(true), None)
            }
            Call::Shortcuts {} => {
                let yes = self.need(What::Shortcuts)?.is_some();
                if yes {
                    self.live.shortcuts(json!(self.manifest.shortcuts));
                }
                (json!(yes), None)
            }
            Call::NextFile {} => match self.live.next_file() {
                Some((n, f)) => (json!(n), Some(f)),
                None => (Value::Null, None),
            },
            Call::DevelopRun { .. } | Call::DevelopInstall { .. } | Call::DevelopReveal { .. } | Call::DevelopPlugins {} | Call::DevelopPlugin { .. } if self.status(What::Developer) != Answer::Allowed => {
                return Err(Problem::new("The app may not make apps.", "Close it, open it again and choose Allow."));
            }
            Call::DevelopRun { project } => (json!(true), Some(workshop::run(self, &project)?)),
            Call::DevelopInstall { file } => (json!(workshop::install(self, &file)?), None),
            Call::DevelopReveal { file } => (json!(workshop::reveal(self, &file)?), None),
            Call::DevelopPlugins {} => (workshop::plugins(self), None),
            Call::DevelopPlugin { id } => (json!(true), Some(workshop::plugin(self, &id)?)),
            Call::Events {} => return Err(Problem::new("Events come on their own connection.", "Update the Satchel SDK.")),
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
            if let Ok(Call::Events {}) = serde_json::from_slice(&line) {
                return self.live.subscribe(client);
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
