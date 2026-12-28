//! satchel-run: opens Satchels and looks after the Satchels folder.
mod broker;
mod live;
mod net;
mod sandbox;
mod seccomp;
mod store;
mod workshop;

use satchel_text::{fill, problem, t};
use satchel_format::{fingerprint, is_own, Manifest, Problem, Result, OWN};
use std::path::{Path, PathBuf};
use store::{notify, Change, Store};

const HELP: &str = "satchel-run ID [--action A] [FILE…]  open an app (or tell the open one)
satchel-run --dev FOLDER [FILE…]   open an unpacked app that is being made
satchel-run ID --plugin            run a plugin on stdin and stdout
satchel-run --add FILE.satch       ask to put it into the Satchels folder
satchel-run --store FILE.satch     add or update it for the Satchel Store, which has checked it
satchel-run --sync                 match the apps to the Satchels folder once
satchel-run --watch                … and again whenever the folder changes
satchel-run --list                 installed apps, as JSON
satchel-run --set ID WHAT VALUE    internet|notifications|microphone|camera|shortcuts|developer
                                   allow|deny|ask, sandbox|bar on|off
satchel-run --remove ID [--yes]     move the app's file to the Trash, after asking
satchel-run --forget ID            delete a removed app's data";

/// The program with MAN's question windows sits beside this one.
fn ask() -> PathBuf {
    let beside = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("satchel-ask"))).filter(|p| p.exists());
    beside.unwrap_or_else(|| "/usr/libexec/man/satchel-ask".into())
}

fn open(store: &Store, id: &str, opening: live::Opening) -> Result<i32> {
    let gone = || Problem::new(format!("{id} is not installed."), "Put its .satch file into the Satchels folder.");
    let c = store.current(id).ok_or_else(gone)?;
    if c.manifest.plugin.is_empty() && live::tell(id, &opening) {
        return Ok(0);
    }
    let _use = store.hold(&c)?;
    let state = store.state(id);
    let icon = store.icon(&c);
    if !state.opened {
        let mut key = [0u8; 32];
        for (i, b) in key.iter_mut().enumerate() {
            *b = state.key.get(i * 2..i * 2 + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).ok_or_else(gone)?;
        }
        let b = broker::Broker::new(c.manifest.clone(), store.clone(), icon.clone(), ask(), live::Live::none());
        // MAN Corporation's own signature was checked when it was added.
        if !is_own(&key) && !b.first_open(&fingerprint(&key)) {
            return Ok(0);
        }
        store.change_state(id, |s| s.opened = true)?;
    }
    if c.manifest.permissions.developer.is_some() {
        let b = broker::Broker::new(c.manifest.clone(), store.clone(), icon.clone(), ask(), live::Live::none());
        // A no counts for today: the next time it is opened the user is asked again.
        if b.status(broker::What::Developer) == broker::Answer::Denied {
            store.change_state(id, |s| s.developer = None)?;
        }
        if b.request(broker::What::Developer) != broker::Answer::Allowed {
            return Ok(0);
        }
        let w = store.workshop();
        std::fs::create_dir_all(&w).map_err(|e| Problem::new(format!("{}: {e}", w.display()), "Check your home folder."))?;
    }
    sandbox::run(sandbox::Start { app: &store.app_dir(&c), manifest: &c.manifest, icon, ask: ask(), store, sandbox: state.sandbox, opening })
}

fn develop(store: &Store, folder: &Path, opening: live::Opening) -> Result<i32> {
    let folder = folder.canonicalize().map_err(|e| Problem::new(format!("{}: {e}", folder.display()), "Run `satchel build` first."))?;
    let text = std::fs::read_to_string(folder.join("satchel.toml")).map_err(|e| Problem::new(format!("satchel.toml: {e}"), "Run `satchel build` first."))?;
    let mut m = Manifest::from_toml(&text)?;
    if m.id.starts_with(OWN) || m.permissions.developer.is_some() {
        return Err(Problem::new("This app only runs with MAN Corporation's signature.", "Build it and put the .satch into the Satchels folder."));
    }
    // Its own answers and data, apart from the installed app's.
    m.id += ".dev";
    m.check()?;
    let icon = ["icon.svg", "icon.png"].iter().map(|i| folder.join(i)).find(|p| p.exists());
    sandbox::run(sandbox::Start { app: &folder, manifest: &m, icon, ask: ask(), store, sandbox: true, opening })
}

/// A .satch opened anywhere: from the folder it starts, from elsewhere MAN offers to add it.
fn add(store: &Store, file: &Path) -> Result<i32> {
    let failed = |e: std::io::Error| Problem::new(format!("{}: {e}", file.display()), "Check the file and the Satchels folder.");
    let file = file.canonicalize().map_err(failed)?;
    let o = match satchel_format::Opened::open(&file) {
        Ok(o) => o,
        Err(p) => {
            notify("Satchels", None, &t("This Satchel cannot be opened"), &problem(&p));
            return Err(p);
        }
    };
    let id = o.header.manifest.id.clone();
    if store.folder.canonicalize().is_ok_and(|f| file.parent() == Some(&f)) {
        store.sync()?;
        return open(store, &id, live::Opening::default());
    }
    let yes = std::process::Command::new(ask()).arg("add").arg(&file).output().is_ok_and(|a| a.stdout == b"allow");
    if !yes {
        return Ok(0);
    }
    let to = store.folder.join(format!("{}.satch", o.header.manifest.name.replace('/', "-")));
    let part = store.folder.join(format!(".adding-{}", std::process::id()));
    std::fs::create_dir_all(&store.folder).and_then(|_| std::fs::copy(&file, &part)).and_then(|_| std::fs::rename(&part, &to)).map_err(failed)?;
    if let Some(p) = store.sync()?.into_iter().find_map(|c| match c { Change::Failed(n, p) if n == o.header.manifest.name => Some(p), _ => None }) {
        notify("Satchels", None, &fill("{n} could not be added", &[("n", &o.header.manifest.name)]), &problem(&p));
        return Err(p);
    }
    notify("Satchels", store.current(&id).and_then(|c| store.icon(&c)).as_deref(), &fill("{n} is ready", &[("n", &o.header.manifest.name)]), &t("You can open it from the launcher."));
    Ok(0)
}

/// From the Satchel Store: somebody looked at the app and the user pressed Get, so nothing is
/// asked again. What the app may do is still asked when it wants it.
fn from_store(store: &Store, file: &Path) -> Result<()> {
    let o = satchel_format::Opened::open(file)?;
    store.put(file, &o)?;
    let (id, name) = (&o.header.manifest.id, &o.header.manifest.name);
    if let Some(p) = store.sync()?.into_iter().find_map(|c| match c { Change::Failed(n, p) if n == *name => Some(p), _ => None }) {
        return Err(p);
    }
    store.dress();
    store.change_state(id, |s| s.opened = true)
}

/// The question before an app goes. `None`: nobody could be asked.
fn sure(kind: &str, files: &[PathBuf]) -> Option<bool> {
    let a = std::process::Command::new(ask()).arg(kind).args(files).stdin(std::process::Stdio::null()).output().ok()?;
    match a.stdout.as_slice() {
        b"allow" => Some(true),
        b"deny" => Some(false),
        _ => None,
    }
}

/// Somebody threw these into the Trash in Files, which does not ask. MAN asks, and puts them
/// back if it was a mistake: with their data and everything they were allowed.
fn ask_about(gone: Vec<(PathBuf, PathBuf, PathBuf)>) {
    std::thread::spawn(move || {
        let files: Vec<PathBuf> = gone.iter().map(|g| g.1.clone()).collect();
        if sure("removed", &files) != Some(false) {
            return;
        }
        for (home, there, note) in gone {
            if !home.exists() && std::fs::rename(&there, &home).or_else(|_| std::fs::copy(&there, &home).and_then(|_| std::fs::remove_file(&there))).is_ok() {
                let _ = std::fs::remove_file(note);
            }
        }
    });
}

/// `asked`: about these the user gets a question, so no notification as well.
fn sync(store: &Store, quiet: bool, asked: &[String]) -> Result<()> {
    for c in store.sync()? {
        let (title, body) = match &c {
            Change::Added(n) => (fill("{n} is ready", &[("n", n)]), t("You can open it from the launcher.")),
            Change::Updated(n) => (fill("{n} was updated", &[("n", n)]), String::new()),
            Change::Removed(n) => (fill("{n} was removed", &[("n", n)]), t("Its data was kept.")),
            Change::Failed(n, p) => (fill("{n} could not be added", &[("n", n)]), problem(p)),
        };
        println!("{title}{}{body}", if body.is_empty() { "" } else { ": " });
        if !quiet && !matches!(&c, Change::Removed(n) if asked.contains(n)) {
            notify("Satchels", None, &title, &body);
        }
    }
    Ok(())
}

fn watch(store: &Store) -> Result<()> {
    use rustix::event::{poll, PollFd, PollFlags, Timespec};
    use rustix::fs::inotify;
    let failed = |e: rustix::io::Errno| Problem::new(format!("The Satchels folder cannot be watched: {e}"), "Restart the computer.");
    if let Err(p) = store.refresh() {
        eprintln!("satchel: {p}");
    }
    loop {
        std::fs::create_dir_all(&store.folder).map_err(|e| Problem::new(format!("{}: {e}", store.folder.display()), "Check your home folder."))?;
        let i = inotify::init(inotify::CreateFlags::CLOEXEC | inotify::CreateFlags::NONBLOCK).map_err(failed)?;
        use inotify::WatchFlags as W;
        inotify::add_watch(&i, &store.folder, W::CLOSE_WRITE | W::MOVED_TO | W::MOVED_FROM | W::DELETE | W::DELETE_SELF | W::MOVE_SELF | W::ONLYDIR).map_err(failed)?;
        // Watching starts before looking, so nothing falls between.
        while store.folder.is_dir() {
            // Whose file is in the Trash now, without anybody having asked.
            let mut gone: Vec<_> = store.all().into_iter().filter(|(id, c)| !c.file.exists() && !store.state(id).leaving).filter_map(|(id, c)| store.in_trash(&c.file).map(|t| (id, c, t))).collect();
            let names: Vec<String> = gone.iter().map(|g| g.1.manifest.name.clone()).collect();
            if let Err(p) = sync(store, false, &names) {
                eprintln!("satchel: {p}");
            }
            let now = store.all();
            gone.retain(|g| !now.iter().any(|n| *n.0 == *g.0));
            if !gone.is_empty() && store.folder.is_dir() {
                ask_about(gone.into_iter().map(|(_, c, (there, note))| (c.file, there, note)).collect());
            }
            store.dress();
            let mut buf = [std::mem::MaybeUninit::uninit(); 4096];
            let mut wait = None;
            // Until something happens, then until it is quiet for a moment.
            while poll(&mut [PollFd::new(&i, PollFlags::IN)], wait.as_ref()).map_err(failed)? > 0 {
                while rustix::io::read(&i, &mut buf[..]).is_ok_and(|(b, _)| !b.is_empty()) {}
                wait = Some(Timespec { tv_sec: 0, tv_nsec: 400_000_000 });
            }
        }
    }
}

fn set(store: &Store, id: &str, what: &str, value: &str) -> Result<()> {
    let bad = || Problem::new("This setting does not exist.", HELP);
    let answer = match value {
        "allow" => Some(true),
        "deny" => Some(false),
        "ask" => None,
        "on" | "off" if matches!(what, "sandbox" | "bar") => None,
        _ => return Err(bad()),
    };
    match what {
        "internet" => store.change_state(id, |s| s.internet = answer),
        "notifications" => store.change_state(id, |s| s.notifications = answer),
        "microphone" => store.change_state(id, |s| s.microphone = answer),
        "camera" => store.change_state(id, |s| s.camera = answer),
        "shortcuts" => store.change_state(id, |s| s.shortcuts = answer),
        "developer" => store.change_state(id, |s| s.developer = answer),
        "bar" if matches!(value, "on" | "off") => store.change_state(id, |s| s.bar = value == "on"),
        "sandbox" if matches!(value, "on" | "off") => store.change_state(id, |s| s.sandbox = value == "on"),
        _ => Err(bad()),
    }
}

fn go(args: &[&str]) -> Result<i32> {
    if let ["--inside", program] = args {
        return Ok(sandbox::inside(program));
    }
    if rustix::process::geteuid().is_root() {
        return Err(Problem::new("Satchels are never run as administrator.", "Open the app as a normal user."));
    }
    let store = Store::user()?;
    match args {
        ["--dev", folder, more @ ..] => return develop(&store, Path::new(folder), live::Opening::from_args(more)?),
        ["--add", file] => return add(&store, Path::new(file)),
        ["--store", file] => from_store(&store, Path::new(file))?,
        ["--sync"] => sync(&store, true, &[])?,
        ["--watch"] => watch(&store)?,
        ["--list"] => {
            let all: Vec<_> = store.all().into_iter().map(|(id, c)| serde_json::json!({ "id": id, "manifest": c.manifest, "state": store.state(&id), "icon": store.icon(&c) })).collect();
            println!("{}", serde_json::to_string_pretty(&all).unwrap());
        }
        ["--set", id, what, value] => set(&store, id, what, value)?,
        ["--remove", id, "--yes"] => store.remove(id)?,
        // Settings waits for the answer to this command, so the question gets its own process.
        ["--remove", id] => {
            store.current(id).ok_or_else(|| Problem::new(format!("{id} is not installed."), "Look at `satchel-run --list`."))?;
            use std::os::unix::process::CommandExt;
            let me = std::env::current_exe().map_err(|e| Problem::new(format!("satchel-run: {e}"), "Try again."))?;
            let null = std::process::Stdio::null;
            std::process::Command::new(me).args(["--ask-remove", id]).stdin(null()).stdout(null()).stderr(null()).process_group(0).spawn().map_err(|e| Problem::new(format!("satchel-run: {e}"), "Try again."))?;
        }
        ["--ask-remove", id] => {
            let c = store.current(id).ok_or_else(|| Problem::new(format!("{id} is not installed."), "Look at `satchel-run --list`."))?;
            if sure("remove", &[c.file]) == Some(true) {
                store.remove(id)?;
            }
        }
        ["--forget", id] => store.forget(id)?,
        [id, more @ ..] if !id.starts_with('-') => {
            let r = live::Opening::from_args(if *more == ["--plugin"] { &[] } else { more }).and_then(|o| open(&store, id, o));
            if let Err(p) = &r {
                notify("Satchels", None, &t("The app could not be opened"), &problem(p));
            }
            return r;
        }
        _ => println!("{HELP}"),
    }
    Ok(0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = go(&args.iter().map(String::as_str).collect::<Vec<_>>()).unwrap_or_else(|p| {
        eprintln!("satchel: {p}");
        1
    });
    std::process::exit(code);
}
