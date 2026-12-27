//! satchel-run: opens Satchels and looks after the Satchels folder.
mod broker;
mod net;
mod sandbox;
mod seccomp;
mod store;

use satchel_format::{fingerprint, Manifest, Problem, Result};
use std::path::{Path, PathBuf};
use store::{notify, Change, Store};

const HELP: &str = "satchel-run ID                     open an app
satchel-run --dev FOLDER           open an unpacked app that is being made
satchel-run --sync                 match the apps to the Satchels folder once
satchel-run --watch                … and again whenever the folder changes
satchel-run --list                 installed apps, as JSON
satchel-run --set ID WHAT VALUE    internet|notifications allow|deny|ask, sandbox on|off
satchel-run --forget ID            delete a removed app's data";

/// The program with MAN's question windows sits beside this one.
fn ask() -> PathBuf {
    let beside = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("satchel-ask"))).filter(|p| p.exists());
    beside.unwrap_or_else(|| "/usr/libexec/man/satchel-ask".into())
}

fn open(store: &Store, id: &str) -> Result<i32> {
    let gone = || Problem::new(format!("{id} is not installed."), "Put its .satch file into the Satchels folder.");
    let c = store.current(id).ok_or_else(gone)?;
    let _use = store.hold(&c)?;
    let state = store.state(id);
    let icon = store.icon(&c);
    if !state.opened {
        let mut key = [0u8; 32];
        for (i, b) in key.iter_mut().enumerate() {
            *b = state.key.get(i * 2..i * 2 + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).ok_or_else(gone)?;
        }
        let b = broker::Broker::new(c.manifest.clone(), store.clone(), icon.clone(), ask());
        if !b.first_open(&fingerprint(&key)) {
            return Ok(0);
        }
        store.change_state(id, |s| s.opened = true)?;
    }
    sandbox::run(sandbox::Start { app: &store.app_dir(&c), manifest: &c.manifest, icon, ask: ask(), store, sandbox: state.sandbox })
}

fn develop(store: &Store, folder: &Path) -> Result<i32> {
    let folder = folder.canonicalize().map_err(|e| Problem::new(format!("{}: {e}", folder.display()), "Run `satchel build` first."))?;
    let text = std::fs::read_to_string(folder.join("satchel.toml")).map_err(|e| Problem::new(format!("satchel.toml: {e}"), "Run `satchel build` first."))?;
    let mut m = Manifest::from_toml(&text)?;
    // Its own answers and data, apart from the installed app's.
    m.id += ".dev";
    m.check()?;
    let icon = ["icon.svg", "icon.png"].iter().map(|i| folder.join(i)).find(|p| p.exists());
    sandbox::run(sandbox::Start { app: &folder, manifest: &m, icon, ask: ask(), store, sandbox: true })
}

fn sync(store: &Store, quiet: bool) -> Result<()> {
    for c in store.sync()? {
        let (title, body) = match &c {
            Change::Added(n) => (format!("{n} is ready"), "You can open it from the launcher.".to_owned()),
            Change::Updated(n) => (format!("{n} was updated"), String::new()),
            Change::Removed(n) => (format!("{n} was removed"), "Its data was kept.".to_owned()),
            Change::Failed(n, p) => (format!("{n} could not be added"), format!("{} {}", p.message, p.fix)),
        };
        println!("{title}{}{body}", if body.is_empty() { "" } else { ": " });
        if !quiet {
            notify("Satchels", None, &title, &body);
        }
    }
    Ok(())
}

fn watch(store: &Store) -> Result<()> {
    use rustix::event::{poll, PollFd, PollFlags, Timespec};
    use rustix::fs::inotify;
    let failed = |e: rustix::io::Errno| Problem::new(format!("The Satchels folder cannot be watched: {e}"), "Restart the computer.");
    loop {
        std::fs::create_dir_all(&store.folder).map_err(|e| Problem::new(format!("{}: {e}", store.folder.display()), "Check your home folder."))?;
        let i = inotify::init(inotify::CreateFlags::CLOEXEC | inotify::CreateFlags::NONBLOCK).map_err(failed)?;
        use inotify::WatchFlags as W;
        inotify::add_watch(&i, &store.folder, W::CLOSE_WRITE | W::MOVED_TO | W::MOVED_FROM | W::DELETE | W::DELETE_SELF | W::MOVE_SELF | W::ONLYDIR).map_err(failed)?;
        // Watching starts before looking, so nothing falls between.
        while store.folder.is_dir() {
            if let Err(p) = sync(store, false) {
                eprintln!("satchel: {p}");
            }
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
        "on" | "off" if what == "sandbox" => None,
        _ => return Err(bad()),
    };
    match what {
        "internet" => store.change_state(id, |s| s.internet = answer),
        "notifications" => store.change_state(id, |s| s.notifications = answer),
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
        ["--dev", folder] => return develop(&store, Path::new(folder)),
        ["--sync"] => sync(&store, true)?,
        ["--watch"] => watch(&store)?,
        ["--list"] => {
            let all: Vec<_> = store.all().into_iter().map(|(id, c)| serde_json::json!({ "id": id, "manifest": c.manifest, "state": store.state(&id), "icon": store.icon(&c) })).collect();
            println!("{}", serde_json::to_string_pretty(&all).unwrap());
        }
        ["--set", id, what, value] => set(&store, id, what, value)?,
        ["--forget", id] => store.forget(id)?,
        [id] if !id.starts_with('-') => {
            let r = open(&store, id);
            if let Err(p) = &r {
                notify("Satchels", None, "The app could not be opened", &format!("{} {}", p.message, p.fix));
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
