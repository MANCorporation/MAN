//! For tools that make apps (Atelier): what they built is run and added from outside their
//! sandbox. They name things inside ~/Atelier only, and nothing is used in place: it is
//! copied first, without following a single link, so it cannot change or point elsewhere.
use crate::broker::Broker;
use rustix::event::{poll, PollFd, PollFlags, Timespec};
use rustix::fs::{open, openat2, Dir, FileType, Mode, OFlags, ResolveFlags};
use satchel_format::Problem;
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::Write;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const MAX_FILES: usize = 20_000;

fn failed(e: impl std::fmt::Display) -> Problem {
    Problem::new(format!("This cannot be used from the folder Atelier: {e}."), "Build the app again.")
}

/// Something in the folder, never outside it and never through a link.
fn inside(root: &OwnedFd, path: &str, flags: OFlags) -> Result<OwnedFd, Problem> {
    openat2(root, path, flags | OFlags::CLOEXEC | if flags == OFlags::PATH { flags } else { OFlags::NONBLOCK }, Mode::empty(), ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_MAGICLINKS).map_err(failed)
}

fn copy_file(from: OwnedFd, to: &Path, run: bool) -> Result<(), Problem> {
    let mut from = File::from(from);
    if !from.metadata().map_err(failed)?.is_file() {
        return Err(failed("it is not a file"));
    }
    let mut out = fs::OpenOptions::new().write(true).create_new(true).open(to).map_err(failed)?;
    std::io::copy(&mut from, &mut out).map_err(failed)?;
    if run {
        use std::os::unix::fs::PermissionsExt;
        out.set_permissions(fs::Permissions::from_mode(0o755)).map_err(failed)?;
    }
    Ok(())
}

fn copy_folder(from: &OwnedFd, to: &Path, left: &mut usize, run: bool) -> Result<(), Problem> {
    fs::create_dir(to).map_err(failed)?;
    for e in Dir::read_from(from).map_err(failed)? {
        let e = e.map_err(failed)?;
        let Ok(name) = e.file_name().to_str() else { return Err(failed("a name is not text")) };
        if name == "." || name == ".." {
            continue;
        }
        *left = left.checked_sub(1).ok_or_else(|| failed("there are too many files"))?;
        let next = to.join(name);
        match e.file_type() {
            FileType::Directory => copy_folder(&inside(from, name, OFlags::RDONLY | OFlags::DIRECTORY)?, &next, left, run || name == "bin")?,
            _ => copy_file(inside(from, name, OFlags::RDONLY)?, &next, run)?,
        }
    }
    Ok(())
}

fn root(b: &Broker) -> Result<OwnedFd, Problem> {
    open(b.store.workshop(), OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC, Mode::empty()).map_err(failed)
}

/// Runs a program of MAN's with the tool at the other end of its output (and input).
/// It ends when the tool closes its end or is gone itself.
fn start(mut c: Command, input: bool, after: impl FnOnce() + Send + 'static) -> Result<File, Problem> {
    let (ours, theirs) = UnixStream::pair().map_err(failed)?;
    let end = || ours.try_clone().map(|s| Stdio::from(OwnedFd::from(s)));
    c.stdin(if input { end().map_err(failed)? } else { Stdio::null() }).stdout(end().map_err(failed)?);
    c.stderr(if input { Stdio::null() } else { end().map_err(failed)? });
    unsafe {
        c.pre_exec(|| rustix::process::set_parent_process_death_signal(Some(rustix::process::Signal::KILL)).map_err(Into::into));
    }
    let (tell, started) = std::sync::mpsc::channel();
    // The child dies with the thread that started it, so this one stays until the end.
    std::thread::spawn(move || {
        let mut child = match c.spawn() {
            Ok(k) => k,
            Err(e) => return drop(tell.send(Err(failed(e)))),
        };
        drop(c);
        let _ = tell.send(Ok(()));
        let code = loop {
            if let Ok(Some(s)) = child.try_wait() {
                break s.code().unwrap_or(1);
            }
            let mut p = [PollFd::from_borrowed_fd(ours.as_fd(), PollFlags::empty())];
            let _ = poll(&mut p, Some(&Timespec { tv_sec: 0, tv_nsec: 50_000_000 }));
            if p[0].revents().contains(PollFlags::HUP) {
                let _ = child.kill();
                let _ = child.wait();
                break 0;
            }
        };
        if !input {
            let _ = (&ours).write_all(format!("\0end {code}\n").as_bytes());
        }
        after();
    });
    started.recv().map_err(failed)??;
    Ok(OwnedFd::from(theirs).into())
}

fn me() -> Result<Command, Problem> {
    std::env::current_exe().map(Command::new).map_err(failed)
}

/// A new, empty place for one copy.
fn place(b: &Broker) -> Result<PathBuf, Problem> {
    let all = b.store.data_dir(&b.manifest.id)?.with_file_name(".workshop");
    fs::create_dir_all(&all).map_err(failed)?;
    // What a crash left behind; a running app's own copy has a living owner.
    for e in fs::read_dir(&all).into_iter().flatten().flatten() {
        let owner = e.file_name().to_string_lossy().split('-').next().unwrap_or_default().to_owned();
        if !Path::new("/proc").join(owner).exists() {
            let _ = fs::remove_dir_all(e.path());
        }
    }
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let p = all.join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    fs::create_dir(&p).map_err(failed)?;
    Ok(p)
}

pub fn run(b: &Broker, project: &str) -> Result<File, Problem> {
    let stage = inside(&root(b)?, &format!("{project}/target/satchel/app"), OFlags::RDONLY | OFlags::DIRECTORY)?;
    let p = place(b)?;
    let gone = { let p = p.clone(); move || drop(fs::remove_dir_all(p)) };
    if let Err(e) = copy_folder(&stage, &p.join("app"), &mut MAX_FILES.clone(), false) {
        gone();
        return Err(e);
    }
    let mut c = me()?;
    c.arg("--dev").arg(p.join("app"));
    start(c, false, gone)
}

pub fn install(b: &Broker, file: &str) -> Result<(), Problem> {
    let from = inside(&root(b)?, file, OFlags::RDONLY)?;
    let p = place(b)?;
    let to = p.join("app.satch");
    let done = copy_file(from, &to, false).and_then(|_| {
        // The copy is what the user is asked about and what is added.
        let s = me()?.arg("--add").arg(&to).stdin(Stdio::null()).status().map_err(failed)?;
        if s.success() { Ok(()) } else { Err(Problem::new("The app could not be added.", "Look at MAN's message about it.")) }
    });
    let _ = fs::remove_dir_all(p);
    done
}

pub fn reveal(b: &Broker, file: &str) -> Result<(), Problem> {
    let root = root(b)?;
    inside(&root, file, OFlags::PATH)?;
    let path = b.store.workshop().join(file);
    let address: String = path.to_string_lossy().bytes().map(|c| if c.is_ascii_alphanumeric() || b"/._-~".contains(&c) { (c as char).to_string() } else { format!("%{c:02X}") }).collect();
    let _ = Command::new("gdbus")
        .args(["call", "--session", "--dest", "org.freedesktop.FileManager1", "--object-path", "/org/freedesktop/FileManager1", "--method", "org.freedesktop.FileManager1.ShowItems"])
        .arg(format!("['file://{address}']"))
        .arg("")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status();
    Ok(())
}

pub fn plugins(b: &Broker) -> Value {
    json!(b.store.all().into_iter().filter(|(_, c)| c.manifest.plugin == "atelier").map(|(id, c)| json!([id, c.manifest.name])).collect::<Vec<_>>())
}

pub fn plugin(b: &Broker, id: &str) -> Result<File, Problem> {
    b.store.current(id).filter(|c| c.manifest.plugin == "atelier").ok_or_else(|| Problem::new("This plugin is not installed.", "Put its .satch file into the Satchels folder."))?;
    let mut c = me()?;
    c.args([id, "--plugin"]);
    start(c, true, || ())
}
