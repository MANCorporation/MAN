//! What is kept, and who may do what.
use rusqlite::{params, Connection, OptionalExtension};
use satchel_format::{Opened, Problem};
use satchel_store::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

/// Waiting apps of one developer, and of all together in bytes.
const WAITING: i64 = 5;
const ROOM: u64 = 4 << 30;
/// An app that unpacks to more than this is not for the store.
const MAX_UNPACKED: u64 = 1 << 30;

/// A refusal: the HTTP status and what to tell.
#[derive(Debug)]
pub struct No(pub u16, pub Problem);

impl No {
    pub fn bad(message: &str, fix: &str) -> Self {
        Self(400, Problem::new(message, fix))
    }
    /// The details are for the server's log, not for the one who asked.
    pub fn inside(e: impl std::fmt::Display) -> Self {
        eprintln!("error: {e}");
        Self(500, Problem::new("The Satchel Store has a problem.", "Try again in a while."))
    }
    fn many() -> Self {
        Self(429, Problem::new("That was a lot for one day.", "Try again tomorrow."))
    }
}
impl From<Problem> for No {
    fn from(p: Problem) -> Self {
        Self(400, p)
    }
}
impl From<rusqlite::Error> for No {
    fn from(e: rusqlite::Error) -> Self {
        Self::inside(e)
    }
}
impl From<std::io::Error> for No {
    fn from(e: std::io::Error) -> Self {
        Self::inside(e)
    }
}
type Answer = Result<Vec<u8>, No>;

fn json(v: &impl serde::Serialize) -> Answer {
    serde_json::to_vec(v).map_err(No::inside)
}

const TABLES: &str = "
PRAGMA journal_mode = WAL;
CREATE TABLE IF NOT EXISTS sent (number INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL, key TEXT NOT NULL, name TEXT NOT NULL, version TEXT NOT NULL, processors TEXT NOT NULL DEFAULT 'x86_64', time INTEGER NOT NULL, size INTEGER NOT NULL, state TEXT NOT NULL, why TEXT NOT NULL DEFAULT '');
CREATE INDEX IF NOT EXISTS sent_id ON sent (id, state);
CREATE INDEX IF NOT EXISTS sent_key ON sent (key);
CREATE TABLE IF NOT EXISTS ratings (number INTEGER PRIMARY KEY AUTOINCREMENT, app TEXT NOT NULL, key TEXT NOT NULL, stars INTEGER NOT NULL, name TEXT NOT NULL, text TEXT NOT NULL, version TEXT NOT NULL, time INTEGER NOT NULL, state INTEGER NOT NULL, answer TEXT NOT NULL DEFAULT '', answer_state INTEGER NOT NULL DEFAULT 0, UNIQUE (app, key));
CREATE TABLE IF NOT EXISTS blocked (key TEXT PRIMARY KEY);
CREATE TABLE IF NOT EXISTS reports (number INTEGER PRIMARY KEY AUTOINCREMENT, app TEXT NOT NULL, why TEXT NOT NULL, text TEXT NOT NULL, time INTEGER NOT NULL, key TEXT NOT NULL, done INTEGER NOT NULL DEFAULT 0, UNIQUE (app, key));
";
// state and answer_state: 0 waits for the owner, 1 shown, 2 hidden.

pub struct Desk {
    db: Mutex<Connection>,
    folder: PathBuf,
    owner: [u8; 32],
    /// How often an address did something today.
    counts: Mutex<(u64, HashMap<String, u32>)>,
    nonces: Mutex<HashMap<String, u64>>,
}

/// One household: an IPv6 network counts as one address.
fn household(from: &str) -> String {
    match from.parse::<std::net::Ipv6Addr>() {
        Ok(a) => a.segments()[..4].iter().map(|s| format!("{s:x}:")).collect(),
        Err(_) => from.chars().take(60).collect(),
    }
}

impl Desk {
    pub fn open(folder: &Path, owner: [u8; 32]) -> Result<Self, Box<dyn std::error::Error>> {
        std::fs::create_dir_all(folder.join("waiting"))?;
        let db = Connection::open(folder.join("store.db"))?;
        db.busy_timeout(std::time::Duration::from_secs(10))?;
        db.execute_batch(TABLES)?;
        // From before apps had a file for each processor.
        if db.prepare("SELECT processors FROM sent").is_err() {
            db.execute("ALTER TABLE sent ADD COLUMN processors TEXT NOT NULL DEFAULT 'x86_64'", [])?;
        }
        // Left by an upload that was cut off.
        for e in std::fs::read_dir(folder.join("waiting"))?.flatten() {
            if e.path().extension().is_some_and(|x| x == "part") {
                std::fs::remove_file(e.path())?;
            }
        }
        Ok(Self { db: Mutex::new(db), folder: folder.into(), owner, counts: Mutex::default(), nonces: Mutex::default() })
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn parcel(&self, number: i64) -> PathBuf {
        self.folder.join(format!("waiting/{number}.parcel"))
    }

    fn count(&self, what: &str, from: &str, most: u32) -> Result<(), No> {
        let mut c = self.counts.lock().unwrap_or_else(|e| e.into_inner());
        let today = now() / 86400;
        if c.0 != today {
            *c = (today, HashMap::new());
        }
        let n = c.1.entry(format!("{what} {}", household(from))).or_default();
        if *n >= most {
            return Err(No::many());
        }
        *n += 1;
        Ok(())
    }

    /// Whose app it is, once it is in the store.
    fn developer(db: &Connection, app: &str) -> rusqlite::Result<Option<String>> {
        db.query_row("SELECT key FROM sent WHERE id = ? AND state = 'published' ORDER BY number LIMIT 1", [app], |r| r.get(0)).optional()
    }

    fn in_store(db: &Connection, app: &str) -> Result<String, No> {
        Self::developer(db, app)?.ok_or_else(|| No(404, Problem::new("This app is not in the Satchel Store.", "Look for it in the store again.")))
    }

    pub fn may_send(&self, from: &str) -> Result<(), No> {
        self.count("publish", from, 20)
    }

    pub fn publish(&self, body: &[u8]) -> Answer {
        let p = Parcel::read(body)?;
        check_time(p.listing.time)?;
        let key = hex(&p.key);
        // One name for each upload: two may come at the same moment.
        let part = self.folder.join(format!("waiting/{}.part", hex(&random()?[..8])));
        let done = (|| -> Result<i64, No> {
            std::fs::write(&part, &p.app)?;
            let o = Opened::open(&part)?;
            check_app(&o, &p.listing, &p.key)?;
            let made_for = satchel_store::processors(&o);
            let processors = made_for.join(" ");
            if o.size() > MAX_UNPACKED {
                return Err(No::bad("The app is too big for the store.", "Unpacked it may have 1 GB."));
            }
            std::fs::write(&part, body)?;
            let mut db = self.db();
            let t = db.transaction()?;
            if Self::developer(&t, &p.listing.id)?.is_some_and(|k| k != key) {
                return Err(No::bad("An app with this id is already in the store, from another developer.", "Give your app an id of its own in satchel.toml."));
            }
            let latest: Vec<(String, String)> = t.prepare("SELECT version, processors FROM sent WHERE id = ? AND key = ? AND state = 'published'")?.query_map([&p.listing.id, &key], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
            if !takes(latest.iter().flat_map(|(v, all)| all.split(' ').map(move |p| (p, v.as_str()))), &p.listing.version, &made_for) {
                return Err(No::bad("This version, or a newer one, is already in the store.", "Make `version` in satchel.toml higher and build again."));
            }
            // Sent again before it was looked at: the new one takes its place.
            let old: Vec<i64> = t.prepare("SELECT number FROM sent WHERE id = ? AND key = ? AND state = 'waiting' AND processors = ?")?.query_map([&p.listing.id, &key, &processors], |r| r.get(0))?.collect::<Result<_, _>>()?;
            for n in &old {
                t.execute("DELETE FROM sent WHERE number = ?", [n])?;
            }
            let mine: i64 = t.query_row("SELECT count(*) FROM sent WHERE key = ? AND state = 'waiting'", [&key], |r| r.get(0))?;
            if mine >= WAITING {
                return Err(No(429, Problem::new("Several of your apps are already waiting.", "Send more when they have been looked at.")));
            }
            let all: i64 = t.query_row("SELECT coalesce(sum(size), 0) FROM sent WHERE state = 'waiting'", [], |r| r.get(0))?;
            if all as u64 + body.len() as u64 > ROOM {
                return Err(No(503, Problem::new("Too many apps are waiting at the moment.", "Try again in a few days.")));
            }
            t.execute("INSERT INTO sent (id, key, name, version, processors, time, size, state) VALUES (?, ?, ?, ?, ?, ?, ?, 'waiting')", params![p.listing.id, key, o.header.manifest.name, p.listing.version, processors, now() as i64, body.len() as i64])?;
            let n = t.last_insert_rowid();
            std::fs::rename(&part, self.parcel(n))?;
            t.commit()?;
            for o in old {
                let _ = std::fs::remove_file(self.parcel(o));
            }
            Ok(n)
        })();
        if done.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        json(&done?)
    }

    pub fn stars(&self) -> Answer {
        let db = self.db();
        let mut all: HashMap<String, Stars> = HashMap::new();
        let mut q = db.prepare("SELECT app, stars, count(*) FROM ratings WHERE key NOT IN (SELECT key FROM blocked) GROUP BY app, stars")?;
        for r in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u8>(1)? as usize, r.get::<_, u32>(2)?)))? {
            let (app, stars, n) = r?;
            all.entry(app).or_default().0[stars.clamp(1, 5) - 1] = n;
        }
        json(&all)
    }

    fn list(db: &Connection, rest: &str, values: impl rusqlite::Params) -> rusqlite::Result<Vec<(String, Feedback, String)>> {
        let sql = format!("SELECT app, number, stars, name, text, version, time, answer, answer_state, key FROM ratings WHERE key NOT IN (SELECT key FROM blocked) AND {rest}");
        let mut q = db.prepare(&sql)?;
        let rows = q.query_map(values, |r| {
            let answer: String = if r.get::<_, i64>(8)? == 1 { r.get(7)? } else { String::new() };
            Ok((r.get(0)?, Feedback { number: r.get(1)?, stars: r.get(2)?, name: r.get(3)?, text: r.get(4)?, version: r.get(5)?, time: r.get::<_, i64>(6)? as u64, answer }, r.get(9)?))
        })?;
        rows.collect()
    }

    pub fn feedback(&self, app: &str) -> Answer {
        let all = Self::list(&self.db(), "app = ? AND text != '' AND state = 1 ORDER BY time DESC LIMIT 200", [app])?;
        json(&all.into_iter().map(|f| f.1).collect::<Vec<_>>())
    }

    pub fn message(&self, kind: &str, body: &[u8], from: &str) -> Answer {
        match kind {
            Rating::KIND => self.rate(body, from)?,
            Unrate::KIND => {
                let (m, key) = unseal::<Unrate>(body)?;
                check_time(m.time)?;
                self.db().execute("DELETE FROM ratings WHERE app = ? AND key = ? AND time <= ?", params![m.app, hex(&key), m.time as i64])?;
            }
            Reply::KIND => {
                let (m, key) = unseal::<Reply>(body)?;
                check_time(m.time)?;
                self.count("reply", from, 200)?;
                let db = self.db();
                if Self::in_store(&db, &m.app)? != hex(&key) {
                    return Err(No(403, Problem::new("Only the developer of the app can answer.", "Use the computer you publish your apps from.")));
                }
                let n = db.execute("UPDATE ratings SET answer = ?, answer_state = CASE WHEN answer = ?1 THEN answer_state ELSE 0 END WHERE number = ? AND app = ? AND state = 1", params![m.text, m.feedback, m.app])?;
                if n == 0 {
                    return Err(No(404, Problem::new("This feedback is no longer there.", "Load the page again.")));
                }
            }
            Report::KIND => {
                let (m, key) = unseal::<Report>(body)?;
                check_time(m.time)?;
                self.count("report", from, 20)?;
                let db = self.db();
                Self::in_store(&db, &m.app)?;
                db.execute("INSERT INTO reports (app, why, text, time, key) VALUES (?, ?, ?, ?, ?) ON CONFLICT (app, key) DO UPDATE SET why = excluded.why, text = excluded.text, time = excluded.time, done = 0", params![m.app, m.why, m.text, now() as i64, hex(&key)])?;
            }
            Mine::KIND => {
                let (m, key) = unseal::<Mine>(body)?;
                check_time(m.time)?;
                return json(&Self::sent(&self.db(), "key = ? ORDER BY number DESC LIMIT 200", [hex(&key)])?);
            }
            Order::KIND => return self.order(body),
            _ => return Err(No(404, Problem::new("The store does not know this message.", "Update MAN."))),
        }
        Ok(b"{}".to_vec())
    }

    fn rate(&self, body: &[u8], from: &str) -> Result<(), No> {
        let (m, key) = unseal::<Rating>(body)?;
        check_time(m.time)?;
        let key = hex(&key);
        self.count("rating", from, 60)?;
        let db = self.db();
        Self::in_store(&db, &m.app)?;
        let known: Option<i64> = db.query_row("SELECT time FROM ratings WHERE app = ? AND key = ?", [&m.app, &key], |r| r.get(0)).optional()?;
        match known {
            Some(t) if t > m.time as i64 => return Ok(()),
            Some(_) => {}
            // New voices for one app from one house: a family, not a crowd.
            None => self.count(&format!("new {}", m.app), from, 6)?,
        }
        // The stars count at once. Words wait for the owner, unless they stayed the same.
        db.execute(
            "INSERT INTO ratings (app, key, stars, name, text, version, time, state) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0)
             ON CONFLICT (app, key) DO UPDATE SET
               state = CASE WHEN text = ?5 AND name = ?4 THEN state ELSE 0 END,
               answer = CASE WHEN text = ?5 THEN answer ELSE '' END,
               answer_state = CASE WHEN text = ?5 THEN answer_state ELSE 0 END,
               stars = ?3, name = ?4, text = ?5, version = ?6, time = ?7",
            params![m.app, key, m.stars, m.name, m.text, m.version, m.time as i64],
        )?;
        Ok(())
    }

    fn sent(db: &Connection, rest: &str, values: impl rusqlite::Params) -> rusqlite::Result<Vec<Sent>> {
        let mut q = db.prepare(&format!("SELECT number, id, name, version, time, state, why, processors FROM sent WHERE {rest}"))?;
        let rows = q.query_map(values, |r| Ok(Sent { number: r.get(0)?, id: r.get(1)?, name: r.get(2)?, version: r.get(3)?, time: r.get::<_, i64>(4)? as u64, state: r.get(5)?, why: r.get(6)?, processors: r.get(7)? }))?;
        rows.collect()
    }

    fn order(&self, body: &[u8]) -> Answer {
        let (o, key) = unseal::<Order>(body)?;
        if key != self.owner {
            return Err(No(403, Problem::new("Only the owner of the store may do this.", "Use the store’s own key.")));
        }
        check_time(o.time)?;
        {
            let mut seen = self.nonces.lock().unwrap_or_else(|e| e.into_inner());
            seen.retain(|_, t| now() < *t + 2 * CLOCK);
            if seen.insert(o.nonce.clone(), now()).is_some() {
                return Err(No(409, Problem::new("This was already done.", "Load the list again.")));
            }
        }
        let gone = || No(404, Problem::new("This is no longer waiting.", "Load the list again."));
        let mut db = self.db();
        let changed = match o.what {
            What::Waiting => {
                let feedback = Self::list(&db, "state = 0 AND text != '' ORDER BY number LIMIT 200", [])?.into_iter().map(|f| (f.0, f.1)).collect();
                let mut q = db.prepare("SELECT number, answer FROM ratings WHERE answer_state = 0 AND answer != ''")?;
                let texts: HashMap<i64, String> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
                let answers = Self::list(&db, "state = 1 AND answer_state = 0 AND answer != '' ORDER BY number LIMIT 200", [])?.into_iter().map(|(a, f, _)| { let answer = texts.get(&f.number).cloned().unwrap_or_default(); (a, Feedback { answer, ..f }) }).collect();
                let mut q = db.prepare("SELECT number, app, why, text, time FROM reports WHERE done = 0 ORDER BY number LIMIT 200")?;
                let reports = q.query_map([], |r| Ok(Reported { number: r.get(0)?, app: r.get(1)?, why: r.get(2)?, text: r.get(3)?, time: r.get::<_, i64>(4)? as u64 }))?.collect::<Result<_, _>>()?;
                return json(&Waiting { apps: Self::sent(&db, "state = 'waiting' ORDER BY number", [])?, feedback, answers, reports });
            }
            What::Fetch { number } => {
                let waits = Self::sent(&db, "number = ? AND state = 'waiting'", [number])?;
                drop(db);
                return if waits.is_empty() { Err(gone()) } else { Ok(std::fs::read(self.parcel(number))?) };
            }
            What::Decide { number, published, why } => {
                let t = db.transaction()?;
                let n = t.execute("UPDATE sent SET state = ?, why = ? WHERE number = ? AND state = 'waiting'", params![if published { "published" } else { "refused" }, why, number])?;
                t.commit()?;
                if n > 0 {
                    let _ = std::fs::remove_file(self.parcel(number));
                }
                n
            }
            What::Feedback { number, show } => db.execute("UPDATE ratings SET state = ? WHERE number = ?", params![if show { 1 } else { 2 }, number])?,
            What::Answer { number, show } => db.execute("UPDATE ratings SET answer_state = ? WHERE number = ?", params![if show { 1 } else { 2 }, number])?,
            What::Reported { number } => db.execute("UPDATE reports SET done = 1 WHERE number = ?", [number])?,
            What::Block { number } => db.execute("INSERT OR REPLACE INTO blocked SELECT key FROM ratings WHERE number = ?", [number])?,
        };
        if changed == 0 { Err(gone()) } else { Ok(b"{}".to_vec()) }
    }
}
