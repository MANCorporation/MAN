//! The real program, asked by the real client.
use satchel_format::{Input, Manifest};
use satchel_store::{client, *};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(folder: &std::path::Path) -> (Server, String) {
    let owner = hex(key(9).verifying_key().as_bytes());
    let mut c = Command::new(env!("CARGO_BIN_EXE_satchel-store-server")).arg(folder).args([&owner, "127.0.0.1:0"]).stdout(Stdio::piped()).spawn().unwrap();
    let mut line = String::new();
    BufReader::new(c.stdout.take().unwrap()).read_line(&mut line).unwrap();
    let at = line.trim().rsplit(' ').next().unwrap().to_owned();
    std::env::set_var("SATCHEL_STORE", format!("http://{at}/store/api"));
    (Server(c), at)
}

fn key(n: u8) -> SigningKey {
    SigningKey::from_bytes(&[n; 32])
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nabc";

fn app(dir: &std::path::Path, id: &str, version: &str, k: &SigningKey, icon: bool) -> Vec<u8> {
    app_for("x86_64", dir, id, version, k, icon)
}

fn app_for(processor: &str, dir: &std::path::Path, id: &str, version: &str, k: &SigningKey, icon: bool) -> Vec<u8> {
    let m = Manifest::from_toml(&format!("id = \"{id}\"\nname = \"Cats\"\nversion = \"{version}\"\ndeveloper = \"Anna\"\nsummary = \"Shows cats\"\ncategory = \"games\"")).unwrap();
    let (a, i, out) = (dir.join("app"), dir.join("icon.png"), dir.join("x.satch"));
    std::fs::write(&a, b"program").unwrap();
    std::fs::write(&i, PNG).unwrap();
    let mut files = vec![Input { path: format!("bin/{processor}/app"), source: a }];
    if icon {
        files.push(Input { path: "icon.png".into(), source: i });
    }
    satchel_format::pack(&m, files, k, &out).unwrap();
    std::fs::read(out).unwrap()
}

fn listing(id: &str, version: &str, app: &[u8]) -> Listing {
    Listing { id: id.into(), version: version.into(), app: Blob::of(app), description: "Cats".into(), news: String::new(), contact: "anna@example.com".into(), shots: vec![Blob::of(PNG)], time: now() }
}

fn waiting() -> Waiting {
    serde_json::from_slice(&client::order(What::Waiting, &key(9)).unwrap()).unwrap()
}

/// A request as it is, for what the client would never send.
fn raw(at: &str, path: &str, from: &str, body: &[u8]) -> (u16, String) {
    let mut s = std::net::TcpStream::connect(at).unwrap();
    let _ = write!(s, "POST /store/api/{path} HTTP/1.1\r\nHost: x\r\nX-Store-From: {from}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    let _ = s.write_all(body);
    let mut t = Vec::new();
    let _ = s.read_to_end(&mut t);
    let t = String::from_utf8_lossy(&t).into_owned();
    (t.split(' ').nth(1).and_then(|c| c.parse().ok()).unwrap_or(0), t)
}

#[test]
fn a_whole_life() {
    let dir = std::env::temp_dir().join(format!("store-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (server, at) = start(&dir.join("data"));
    let (anna, eva, thief, owner) = (key(1), key(2), key(3), key(9));
    let id = "com.anna.cats";
    let shots = [PNG.to_vec()];
    let send = |id: &str, v: &str, k: &SigningKey| { let a = app(&dir, id, v, k, true); client::publish(&listing(id, v, &a), &a, &shots, k) };
    let rate = |stars, text: &str, k: &SigningKey, time| client::send(&Rating { app: id.into(), version: "1.0".into(), stars, name: "Eva".into(), text: text.into(), time }, k);

    // Nothing is in the store until the owner says so.
    send(id, "1.0", &anna).unwrap();
    send(id, "1.0", &anna).unwrap();
    let w = waiting();
    assert_eq!(w.apps.len(), 1, "sent twice, waits once");
    assert_eq!(client::mine(&anna).unwrap()[0].state, "waiting");
    assert!(client::mine(&eva).unwrap().is_empty());
    assert!(rate(5, "", &eva, now()).is_err());

    // Only the owner decides.
    let n = w.apps[0].number;
    let yes = || What::Decide { number: n, published: true, why: String::new() };
    assert!(client::order(yes(), &anna).unwrap_err().message.contains("owner"));
    assert!(client::order(What::Waiting, &thief).is_err() && client::order(What::Fetch { number: n }, &anna).is_err());
    let p = Parcel::read(&client::order(What::Fetch { number: n }, &owner).unwrap()[..]).unwrap();
    assert_eq!((p.listing.contact.as_str(), p.key), ("anna@example.com", anna.verifying_key().to_bytes()));
    client::order(yes(), &owner).unwrap();
    assert!(client::order(yes(), &owner).is_err(), "decided once");
    assert_eq!(client::mine(&anna).unwrap()[0].state, "published");
    assert_eq!(std::fs::read_dir(dir.join("data/waiting")).unwrap().count(), 0);

    // The same order again, word for word.
    let o = seal(&Order { time: now(), nonce: hex(&[7; 32]), what: What::Waiting }, &owner).unwrap();
    assert_eq!((raw(&at, "order", "", &o).0, raw(&at, "order", "", &o).0), (200, 409));
    let old = seal(&Order { time: now() - 3600, nonce: hex(&[8; 32]), what: What::Waiting }, &owner).unwrap();
    assert_eq!(raw(&at, "order", "", &old).0, 400);

    // Nobody takes over an app, and versions only go up.
    assert!(send(id, "2.0", &thief).unwrap_err().message.contains("another developer"));
    assert!(send(id, "1.0", &anna).unwrap_err().message.contains("already"));
    // The same version for the other processor is welcome, waits beside others, and is there once.
    let arm = || { let a = app_for("aarch64", &dir, id, "1.0", &anna, true); client::publish(&listing(id, "1.0", &a), &a, &shots, &anna) };
    arm().unwrap();
    send(id, "1.1", &anna).unwrap();
    let w = waiting();
    assert_eq!(w.apps.iter().map(|a| (a.version.as_str(), a.processors.as_str())).collect::<Vec<_>>(), [("1.0", "aarch64"), ("1.1", "x86_64")]);
    client::order(What::Decide { number: w.apps[1].number, published: false, why: "No.".into() }, &owner).unwrap();
    client::order(What::Decide { number: w.apps[0].number, published: true, why: String::new() }, &owner).unwrap();
    assert!(arm().unwrap_err().message.contains("already"));
    let a = app(&dir, "com.anna.dogs", "1.0", &anna, false);
    assert!(client::publish(&listing("com.anna.dogs", "1.0", &a), &a, &shots, &anna).unwrap_err().message.contains("icon"));
    // An app of someone else with one's own page.
    let a = app(&dir, "com.anna.dogs", "1.0", &anna, true);
    assert!(client::publish(&listing("com.anna.dogs", "1.0", &a), &a, &shots, &thief).unwrap_err().message.contains("someone else"));
    send("com.anna.dogs", "1.0", &anna).unwrap();
    client::order(What::Decide { number: waiting().apps[0].number, published: false, why: "It does not start.".into() }, &owner).unwrap();
    assert_eq!(client::mine(&anna).unwrap()[0].why, "It does not start.");

    // Stars count at once and once for each computer; words wait.
    rate(2, "Hm", &eva, now() - 5).unwrap();
    rate(4, "Lovely", &eva, now()).unwrap();
    rate(1, "Late", &eva, now() - 60).unwrap();
    rate(5, "", &thief, now()).unwrap();
    assert_eq!(client::stars().unwrap()[id], Stars([0, 0, 0, 1, 1]));
    assert!(client::feedback(id).unwrap().is_empty());
    let w = waiting();
    assert_eq!((w.feedback.len(), w.feedback[0].1.text.as_str()), (1, "Lovely"));
    let f = w.feedback[0].1.number;
    client::order(What::Feedback { number: f, show: true }, &owner).unwrap();
    assert_eq!(client::feedback(id).unwrap()[0].text, "Lovely");

    // The developer answers, nobody else.
    let reply = |k: &SigningKey, text: &str| client::send(&Reply { app: id.into(), feedback: f, text: text.into(), time: now() }, k);
    assert!(reply(&thief, "Ha").is_err());
    reply(&anna, "Thank you!").unwrap();
    assert_eq!(client::feedback(id).unwrap()[0].answer, "");
    assert_eq!(waiting().answers[0].1.answer, "Thank you!");
    client::order(What::Answer { number: f, show: true }, &owner).unwrap();
    assert_eq!(client::feedback(id).unwrap()[0].answer, "Thank you!");
    // More stars with the same words stay shown; new words wait again and lose the answer.
    rate(5, "Lovely", &eva, now()).unwrap();
    assert_eq!(client::feedback(id).unwrap()[0].answer, "Thank you!");
    rate(5, "Changed", &eva, now()).unwrap();
    assert!(client::feedback(id).unwrap().is_empty() && waiting().answers.is_empty());

    client::send(&Report { app: id.into(), why: "copied".into(), text: String::new(), time: now() }, &eva).unwrap();
    let r = waiting().reports;
    client::order(What::Reported { number: r[0].number }, &owner).unwrap();
    assert!(waiting().reports.is_empty());

    client::order(What::Block { number: f }, &owner).unwrap();
    assert_eq!(client::stars().unwrap()[id], Stars([0, 0, 0, 0, 1]));
    client::send(&Unrate { app: id.into(), time: now() }, &thief).unwrap();
    assert!(client::stars().unwrap().is_empty());

    // A crowd from one address.
    let vote = |n: u8, from: &str| raw(&at, "rating", from, &seal(&Rating { app: id.into(), version: "1.0".into(), stars: 5, name: String::new(), text: String::new(), time: now() }, &key(n)).unwrap()).0;
    let got: Vec<u16> = (20..28).map(|n| vote(n, &format!("2001:db8:1:2::{n}"))).collect();
    assert_eq!(got, [200, 200, 200, 200, 200, 200, 429, 429]);
    assert_eq!(vote(40, "2001:db8:1:3::1"), 200);

    // Rubbish.
    assert_eq!(raw(&at, "rating", "", b"{}").0, 400);
    assert_eq!(raw(&at, "nothing", "", b"{}").0, 404);
    assert_eq!(raw(&at, "publish", "", &[255; 5000]).0, 400);
    assert!(raw(&at, "rating", "", &vec![b'x'; 1 << 18]).0 >= 400);
    assert_eq!(client::stars().unwrap()[id].count(), 7);

    // Everything is still there after a restart.
    drop(server);
    let (_server, _) = start(&dir.join("data"));
    assert_eq!(client::stars().unwrap()[id].count(), 7);
    let _ = std::fs::remove_dir_all(&dir);
}
