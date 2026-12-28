//! Starts an app: bubblewrap around it, the broker beside it.
use crate::broker::Broker;
use crate::live::{Live, Opening};
use crate::store::{Store, ARCH};
use crate::{net, seccomp};
use rustix::fs::{memfd_create, MemfdFlags};
use rustix::io::{fcntl_setfd, FdFlags};
use satchel_format::{Manifest, Problem, Result};
use std::ffi::OsString;
use std::fs::{self, DirBuilder, File};
use std::io::{Seek, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixListener;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

const NET: &str = "/run/satchel/net";

fn io(what: &str, e: std::io::Error) -> Problem {
    Problem::new(format!("{what}: {e}"), "Restart the computer; if it happens again, reinstall MAN's Satchel support.")
}

/// What of /etc an app needs to draw text and check websites' certificates.
const ETC: &[&str] = &["fonts", "ssl/certs", "ca-certificates.conf", "ld.so.cache", "localtime", "alternatives", "gtk-4.0", "vulkan", "glvnd", "drirc"];
const PASS_ENV: &[&str] = &["LANG", "LANGUAGE", "LC_ALL", "LC_TIME", "LC_NUMERIC", "LC_MESSAGES", "LC_MONETARY", "GDK_SCALE", "GSK_RENDERER", "XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"];

struct Args(Vec<OsString>);
impl Args {
    fn add<S: Into<OsString> + Clone>(&mut self, a: &[S]) {
        self.0.extend(a.iter().cloned().map(Into::into));
    }
    fn bind(&mut self, how: &str, from: &Path, to: &str) {
        self.0.extend([how.into(), from.into(), to.into()]);
    }
    fn env(&mut self, k: &str, v: &str) {
        self.add(&["--setenv", k, v]);
    }
}

fn runtime_dir() -> Result<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|p| p.is_absolute()).ok_or_else(|| Problem::new("There is no desktop session.", "Open the app from the desktop."))
}

/// This app's own meeting place with the broker; removed when it ends.
struct Meeting(PathBuf);
impl Meeting {
    fn new() -> Result<Self> {
        let all = runtime_dir()?.join("satchel");
        for e in fs::read_dir(&all).into_iter().flatten().flatten() {
            let gone = e.file_name().to_str().is_some_and(|p| p.parse::<u32>().is_ok() && !Path::new("/proc").join(p).exists());
            if gone {
                let _ = fs::remove_dir_all(e.path());
            }
        }
        let d = all.join(std::process::id().to_string());
        DirBuilder::new().recursive(true).mode(0o700).create(&d).map_err(|e| io("Starting the app", e))?;
        Ok(Self(d))
    }
    fn socket(&self, name: &str) -> Result<UnixListener> {
        UnixListener::bind(self.0.join(name)).map_err(|e| io("Starting the app", e))
    }
}
impl Drop for Meeting {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn arguments(app: &Path, data: &Path, meeting: &Path, manifest: &Manifest, seccomp: i32, a11y: Option<&Path>, workshop: Option<&Path>) -> Result<Args> {
    let mut a = Args(Vec::new());
    a.add(&["--unshare-all", "--unshare-user", "--disable-userns", "--die-with-parent", "--new-session", "--hostname", "satchel", "--clearenv"]);
    a.add(&["--ro-bind", "/usr", "/usr", "--proc", "/proc", "--dev", "/dev"]);
    for d in ["bin", "sbin", "lib", "lib64"] {
        if Path::new("/usr").join(d).exists() {
            a.add(&["--symlink".to_owned(), format!("usr/{d}"), format!("/{d}")]);
        }
    }
    for e in ETC {
        let p = Path::new("/etc").join(e);
        a.bind("--ro-bind-try", &p, &p.to_string_lossy());
    }
    a.bind("--ro-bind-try", Path::new("/var/cache/fontconfig"), "/var/cache/fontconfig");
    // The graphics card: only the part for drawing, not for controlling screens.
    for e in fs::read_dir("/dev/dri").into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("renderD")) {
        a.bind("--dev-bind-try", &e.path(), &e.path().to_string_lossy());
    }
    for n in ["/dev/nvidiactl", "/dev/nvidia0", "/dev/nvidia-modeset"] {
        a.bind("--dev-bind-try", Path::new(n), n);
    }
    for s in ["/sys/dev/char", "/sys/devices"] {
        a.bind("--ro-bind-try", Path::new(s), s);
    }
    a.add(&["--size", "1073741824", "--tmpfs", "/tmp"]);
    a.bind("--ro-bind", app, "/app");
    a.bind("--bind", data, "/home/app");
    if let Some(w) = workshop {
        // Its place must be a real folder, not a link the app left there.
        let at = data.join("Atelier");
        if at.is_symlink() || at.is_file() {
            let _ = fs::remove_file(&at);
        }
        a.bind("--bind", w, "/home/app/Atelier");
    }
    // MAN's look, chosen by the user, for GTK apps.
    if let Some(home) = std::env::var_os("HOME") {
        for f in ["gtk.css", "settings.ini"] {
            a.bind("--ro-bind-try", &Path::new(&home).join(".config/gtk-4.0").join(f), &format!("/run/look/gtk-4.0/{f}"));
        }
    }
    a.bind("--ro-bind", meeting, "/run/satchel");
    let me = std::env::current_exe().map_err(|e| io("Starting the app", e))?;
    a.bind("--ro-bind", &me, "/run/satchel-init");

    a.add(&["--perms", "0700", "--size", "67108864", "--tmpfs", "/run/user/app"]);
    if let Some(w) = std::env::var_os("WAYLAND_DISPLAY").filter(|w| !w.is_empty()) {
        a.bind("--ro-bind-try", &runtime_dir()?.join(w), "/run/user/app/wayland-0");
        a.env("WAYLAND_DISPLAY", "wayland-0");
    }
    if let Some(socket) = a11y {
        a.bind("--ro-bind", socket, "/run/user/app/a11y");
        a.env("AT_SPI_BUS_ADDRESS", "unix:path=/run/user/app/a11y");
    }
    for k in PASS_ENV {
        if let Ok(v) = std::env::var(k) {
            a.env(k, &v);
        }
    }
    a.env("XDG_RUNTIME_DIR", "/run/user/app");
    a.env("HOME", "/home/app");
    a.env("PATH", "/usr/bin");
    a.env("GDK_BACKEND", "wayland");
    // Settings in the app's own folder; there is no settings service in here.
    a.env("GSETTINGS_BACKEND", "keyfile");
    a.env("LD_LIBRARY_PATH", &format!("/app/lib/{ARCH}"));
    a.env("SATCHEL", "1");
    a.env("SATCHEL_ID", &manifest.id);
    a.env("SATCHEL_RESOURCES", "/app/resources");
    a.env("SATCHEL_SOCKET", "/run/satchel/api");
    a.add(&["--chdir", "/home/app", "--remount-ro", "/", "--seccomp"]);
    a.add(&[seccomp.to_string()]);
    a.add(&["--", "/run/satchel-init", "--inside"]);
    a.add(&[format!("/app/bin/{ARCH}/app")]);
    Ok(a)
}

/// For screen readers: a filtered way to their bus that lets the app describe its
/// own window and hear nothing about others (the same rules as Flatpak's).
fn accessibility(dir: &Path) -> Option<(PathBuf, std::process::Child, std::io::PipeReader)> {
    let on = Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "toolkit-accessibility"]).output().ok()?;
    if !on.stdout.starts_with(b"true") {
        return None;
    }
    let bus = Command::new("gdbus").args(["call", "--session", "--dest", "org.a11y.Bus", "--object-path", "/org/a11y/bus", "--method", "org.a11y.Bus.GetAddress"]).output().ok()?;
    let bus = String::from_utf8(bus.stdout).ok()?.split('\'').nth(1)?.to_owned();
    let socket = dir.join("a11y");
    let (mut ready, theirs) = std::io::pipe().ok()?;
    fcntl_setfd(&theirs, FdFlags::empty()).ok()?;
    let mut c = Command::new("xdg-dbus-proxy");
    c.arg(format!("--fd={}", theirs.as_raw_fd())).arg(bus).arg(&socket).args(["--filter", "--sloppy-names"]);
    for call in ["Socket.Embed@/org/a11y/atspi/accessible/root", "Socket.Unembed@/org/a11y/atspi/accessible/root", "Registry.GetRegisteredEvents@/org/a11y/atspi/registry", "DeviceEventController.GetKeystrokeListeners@/org/a11y/atspi/registry/deviceeventcontroller", "DeviceEventController.GetDeviceEventListeners@/org/a11y/atspi/registry/deviceeventcontroller", "DeviceEventController.NotifyListenersSync@/org/a11y/atspi/registry/deviceeventcontroller", "DeviceEventController.NotifyListenersAsync@/org/a11y/atspi/registry/deviceeventcontroller"] {
        c.arg(format!("--call=org.a11y.atspi.Registry=org.a11y.atspi.{call}"));
    }
    let child = c.spawn().ok()?;
    drop(theirs);
    // One byte when it listens. It ends by itself when we close this pipe.
    std::io::Read::read_exact(&mut ready, &mut [0]).ok()?;
    Some((socket, child, ready))
}

pub struct Start<'a> {
    pub app: &'a Path,
    pub manifest: &'a Manifest,
    pub icon: Option<PathBuf>,
    pub ask: PathBuf,
    pub store: &'a Store,
    pub sandbox: bool,
    pub opening: Opening,
}

/// Runs the app until it ends; its exit code.
pub fn run(s: Start) -> Result<i32> {
    let data = s.store.data_dir(&s.manifest.id)?;
    let meeting = Meeting::new()?;
    let (api, web) = (meeting.socket("api")?, meeting.socket("net")?);
    let filter: File = memfd_create("satchel-seccomp", MemfdFlags::empty()).map_err(|e| io("Starting the app", e.into()))?.into();
    (&filter).write_all(&seccomp::program()).and_then(|_| (&filter).rewind()).map_err(|e| io("Starting the app", e))?;

    let live = Live::new(s.manifest, s.icon.as_deref(), &runtime_dir()?, s.opening)?;
    let mut a11y = if s.sandbox && s.manifest.plugin.is_empty() { accessibility(&live.dir) } else { None };

    // Only once the user allowed it, see main::open.
    let workshop = (s.manifest.permissions.developer.is_some() && s.store.state(&s.manifest.id).developer == Some(true)).then(|| s.store.workshop());
    let mut c = if s.sandbox {
        let mut c = Command::new("bwrap");
        c.args(arguments(s.app, &data, &meeting.0, s.manifest, filter.as_raw_fd(), a11y.as_ref().map(|a| a.0.as_path()), workshop.as_deref())?.0);
        c
    } else {
        // The user chose this in Settings, against advice.
        let mut c = Command::new(s.app.join(format!("bin/{ARCH}/app")));
        c.env("LD_LIBRARY_PATH", s.app.join("lib").join(ARCH))
            .env("SATCHEL", "1")
            .env("SATCHEL_ID", &s.manifest.id)
            .env("SATCHEL_RESOURCES", s.app.join("resources"))
            .env("SATCHEL_DATA", &data)
            .env("SATCHEL_SOCKET", meeting.0.join("api"));
        c
    };
    let mut child = c.spawn().map_err(|e| Problem::new(format!("The app could not be started: {e}"), "Check that bubblewrap is installed."))?;
    // Nothing started from here on (questions, notifications) may inherit it.
    let _ = fcntl_setfd(&filter, FdFlags::CLOEXEC);
    drop(filter);

    let broker = Arc::new(Broker::new(s.manifest.clone(), s.store.clone(), s.icon, s.ask, live.clone()));
    let b = broker.clone();
    std::thread::spawn(move || broker.listen(api));
    std::thread::spawn(move || net::listen(b, web));
    let l = live.clone();
    std::thread::spawn(move || l.listen());
    let end = child.wait().map_err(|e| io("Waiting for the app", e))?;
    live.end();
    if let Some((_, proxy, ready)) = &mut a11y {
        let _ = (&mut *ready, proxy.kill(), proxy.wait());
    }
    Ok(end.code().unwrap_or_else(|| 128 + end.signal().unwrap_or(0)))
}

/// The first program inside the sandbox: opens the relay, then runs the app.
pub fn inside(program: &str) -> i32 {
    let mut c = Command::new(program);
    look();
    match net::relay(NET) {
        Ok(port) => {
            let proxy = format!("http://127.0.0.1:{port}");
            for k in ["http_proxy", "https_proxy", "HTTP_PROXY", "HTTPS_PROXY", "all_proxy", "ALL_PROXY"] {
                c.env(k, &proxy);
            }
        }
        Err(e) => eprintln!("satchel: no internet relay: {e}"),
    }
    match c.status() {
        Ok(s) => s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0)),
        Err(e) => {
            eprintln!("satchel: the app could not be started: {e}");
            126
        }
    }
}

/// GTK reads the user's style only from the app's own settings folder. The link is
/// made in here, where a prepared folder could not lead anywhere outside.
fn look() {
    let dir = Path::new("/home/app/.config/gtk-4.0");
    let _ = fs::create_dir_all(dir);
    for f in ["gtk.css", "settings.ini"] {
        let (from, to) = (Path::new("/run/look/gtk-4.0").join(f), dir.join(f));
        let ours = fs::read_link(&to).is_ok_and(|l| l.starts_with("/run/look"));
        if ours && !from.exists() {
            let _ = fs::remove_file(&to);
        } else if from.exists() && !to.exists() {
            let _ = fs::remove_file(&to);
            let _ = std::os::unix::fs::symlink(&from, &to);
        }
    }
}
