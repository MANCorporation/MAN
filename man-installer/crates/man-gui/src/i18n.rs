//! Translations of MAN's own apps. Catalogs are standard gettext `.mo` files
//! (`/usr/share/locale/<lang>/LC_MESSAGES/man-installer.mo`, built from
//! `po/<lang>.po`). The language follows the session, and MAN Setup switches it
//! while running: pages built after `set_language` use the new language.
use std::collections::HashMap;
use std::sync::RwLock;

pub const DOMAIN: &str = "man-installer";
const LOCALE_DIR: &str = "/usr/share/locale";

type Catalog = HashMap<String, &'static str>;

static CATALOG: RwLock<Option<&'static Catalog>> = RwLock::new(None);
static LANGUAGE: RwLock<String> = RwLock::new(String::new());

/// Marks a message for translation where `tr` cannot run (constants);
/// translate it with `tr` where it is shown.
pub const fn n_(msgid: &'static str) -> &'static str {
    msgid
}

/// Translate a message written in the source.
pub fn tr(msgid: &'static str) -> &'static str {
    lookup(msgid).unwrap_or(msgid)
}

/// Translate a message known only at run time, e.g. one sent by the system
/// helper. Unknown messages are returned unchanged.
pub fn tr_dyn(msgid: &str) -> String {
    if let Some(t) = lookup(msgid) {
        return t.to_string();
    }
    for pattern in HELPER_MESSAGES {
        if let (Some(values), Some(t)) = (captures(pattern, msgid), lookup(pattern)) {
            let values: Vec<(&str, String)> = values.into_iter().map(|(k, v)| (k, if k == "name" { snapshot_name(v) } else { v.to_string() })).collect();
            let values: Vec<(&str, &str)> = values.iter().map(|(k, v)| (*k, v.as_str())).collect();
            return fill_captures(t, &values);
        }
    }
    msgid.to_string()
}

/// What the system helper says when it is done. It writes English with the
/// names already filled in; `tr_dyn` finds the sentence here and puts the same
/// names into the translation.
const HELPER_MESSAGES: &[&str] = &[
    n_("MAN is ready."),
    n_("MAN is ready. After the restart, your disk is encrypted in the background while you use the computer."),
    n_("MAN was installed on {disk} ({path})."),
    n_("Snapshot “{name}” created."),
    n_("Snapshot deleted."),
    n_("Snapshot settings saved."),
    n_("The system will be restored to “{name}” when you restart."),
    n_("MAN {version} is ready to install. Restart the computer to finish."),
    n_("“{disk}” is erased."),
    n_("Daily snapshot"),
    n_("Fresh installation"),
];

/// The name of a snapshot. MAN names its own ones in English when it makes
/// them; those are shown translated, names people gave stay as they are.
pub fn snapshot_name(description: &str) -> String {
    let prefixed = |label: &str, rest: String| lookup(label).map(|l| format!("{l}: {rest}"));
    let known = match description {
        "Before software update" => lookup(n_("Before update")).map(str::to_string),
        "System before reinstalling" => lookup(n_("Before reinstall")).map(str::to_string),
        "Daily snapshot" | "Fresh installation" => lookup(description).map(str::to_string),
        d => {
            if let Some(version) = d.strip_prefix("Before update to ") {
                prefixed("Before update", version.to_string())
            } else if let Some(name) = d.strip_prefix("Before restoring ") {
                prefixed("Before restore", snapshot_name(name))
            } else {
                None
            }
        }
    };
    known.unwrap_or_else(|| description.to_string())
}

/// The values of the `{name}` places if `text` is `pattern` filled in.
fn captures<'a>(pattern: &'a str, text: &'a str) -> Option<Vec<(&'a str, &'a str)>> {
    let mut parts = pattern.split('{');
    let mut rest = text.strip_prefix(parts.next()?)?;
    let mut out = Vec::new();
    let places: Vec<&str> = parts.collect();
    for (i, p) in places.iter().enumerate() {
        let (name, literal) = p.split_once('}')?;
        // The last fixed piece must end the text; names may contain it before.
        let at = if i + 1 == places.len() { rest.len().checked_sub(literal.len()).filter(|&n| rest.ends_with(literal) && n > 0)? } else { rest.rfind(literal)? };
        out.push((name, &rest[..at]));
        rest = &rest[at + literal.len()..];
    }
    rest.is_empty().then_some(out)
}

/// One pass, so a name that looks like a place is left alone.
fn fill_captures(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        match after.split_once('}').and_then(|(n, tail)| values.iter().find(|(k, _)| *k == n).map(|(_, v)| (*v, tail))) {
            Some((v, tail)) => {
                out.push_str(v);
                rest = tail;
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out + rest
}

/// Translate, then fill `{name}` placeholders.
pub fn trf(msgid: &'static str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    fill(tr(msgid), args)
}

pub fn fill(template: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut out = template.to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), &value.to_string());
    }
    out
}

fn lookup(msgid: &str) -> Option<&'static str> {
    let cat = *CATALOG.read().ok()?;
    cat?.get(msgid).copied().filter(|s| !s.is_empty())
}

/// Locale the apps are shown in, e.g. "cs_CZ.UTF-8" (empty: English).
pub fn language() -> String {
    LANGUAGE.read().map(|l| l.clone()).unwrap_or_default()
}

/// The session's language from the environment, as gettext chooses it.
fn session_language() -> String {
    for var in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(var) {
            let first = v.split(':').next().unwrap_or("").trim().to_string();
            if !first.is_empty() {
                return first;
            }
        }
    }
    String::new()
}

/// Catalog names to try for a locale: "pt_BR.UTF-8" → pt_BR, pt.
fn candidates(locale: &str) -> Vec<String> {
    let base = locale.split(['.', '@']).next().unwrap_or("");
    let mut v = vec![base.to_string()];
    if let Some((ll, _)) = base.split_once('_') {
        v.push(ll.to_string());
    }
    v.retain(|s| !s.is_empty() && s != "C" && s != "POSIX");
    v
}

/// Load the catalog of `domain` for `locale` from the locale directory.
pub fn load_catalog(domain: &str, locale: &str) -> Option<HashMap<String, String>> {
    candidates(locale).iter().find_map(|c| {
        let path = format!("{LOCALE_DIR}/{c}/LC_MESSAGES/{domain}.mo");
        std::fs::read(path).ok().and_then(|data| parse_mo(&data))
    })
}

/// Use the session's language. Call once at start.
pub fn init() {
    set_language(&session_language());
}

/// Switch the apps' language; widgets built afterwards use it.
pub fn set_language(locale: &str) {
    let cat = load_catalog(DOMAIN, locale).map(|c| {
        let leaked: Catalog = c.into_iter().map(|(k, v)| (k, &*Box::leak(v.into_boxed_str()))).collect();
        &*Box::leak(Box::new(leaked))
    });
    if let Ok(mut c) = CATALOG.write() {
        *c = cat;
    }
    if let Ok(mut l) = LANGUAGE.write() {
        *l = locale.to_string();
    }
    let rtl = matches!(candidates(locale).last().map(String::as_str), Some("ar" | "he" | "fa" | "ur" | "yi"));
    if gtk::is_initialized_main_thread() {
        gtk::Widget::set_default_direction(if rtl { gtk::TextDirection::Rtl } else { gtk::TextDirection::Ltr });
    }
}

/// Parse a gettext `.mo` file (either byte order). Contexts and plural forms
/// are kept as gettext stores them; MAN's catalogs use neither.
pub fn parse_mo(data: &[u8]) -> Option<HashMap<String, String>> {
    let word = |at: usize, le: bool| -> Option<usize> {
        let b: [u8; 4] = data.get(at..at + 4)?.try_into().ok()?;
        Some(if le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) } as usize)
    };
    let le = match word(0, true)? {
        0x9504_12de => true,
        0xde12_0495 => false,
        _ => return None,
    };
    let n = word(8, le)?;
    let originals = word(12, le)?;
    let translations = word(16, le)?;
    let string = |table: usize, i: usize| -> Option<String> {
        let len = word(table + i * 8, le)?;
        let off = word(table + i * 8 + 4, le)?;
        String::from_utf8(data.get(off..off + len)?.to_vec()).ok()
    };
    let mut map = HashMap::with_capacity(n);
    for i in 0..n {
        let (k, v) = (string(originals, i)?, string(translations, i)?);
        if !k.is_empty() {
            map.insert(k, v);
        }
    }
    Some(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A two-entry little-endian .mo, as msgfmt writes it.
    fn sample() -> Vec<u8> {
        let entries = [("", "Content-Type: text/plain; charset=UTF-8\n"), ("Next", "Další")];
        let n = entries.len();
        let mut out = vec![];
        let header = 28;
        let otab = header;
        let ttab = otab + n * 8;
        let mut strings = vec![];
        let mut pos = ttab + n * 8;
        let mut o = vec![];
        let mut t = vec![];
        for (k, _) in &entries {
            o.push((k.len(), pos));
            strings.extend_from_slice(k.as_bytes());
            strings.push(0);
            pos += k.len() + 1;
        }
        for (_, v) in &entries {
            t.push((v.len(), pos));
            strings.extend_from_slice(v.as_bytes());
            strings.push(0);
            pos += v.len() + 1;
        }
        for x in [0x9504_12deu32, 0, n as u32, otab as u32, ttab as u32, 0, 0] {
            out.extend_from_slice(&x.to_le_bytes());
        }
        for (l, p) in o.iter().chain(t.iter()) {
            out.extend_from_slice(&(*l as u32).to_le_bytes());
            out.extend_from_slice(&(*p as u32).to_le_bytes());
        }
        out.extend_from_slice(&strings);
        out
    }

    #[test]
    fn reads_mo() {
        let m = parse_mo(&sample()).unwrap();
        assert_eq!(m.get("Next").map(String::as_str), Some("Další"));
        assert!(!m.contains_key(""));
        assert!(parse_mo(b"nonsense").is_none());
    }

    #[test]
    fn candidates_and_fill() {
        assert_eq!(candidates("pt_BR.UTF-8"), vec!["pt_BR", "pt"]);
        assert_eq!(candidates("sr_RS.UTF-8@latin"), vec!["sr_RS", "sr"]);
        assert!(candidates("C.UTF-8").is_empty());
        assert_eq!(fill("{a} of {b}", &[("a", &1), ("b", &"two")]), "1 of two");
    }
}

#[cfg(test)]
mod helper_message_tests {
    use super::*;

    #[test]
    fn finds_names() {
        let p = "MAN was installed on {disk} ({path}).";
        assert_eq!(captures(p, "MAN was installed on Virtual Disk (/dev/vda)."), Some(vec![("disk", "Virtual Disk"), ("path", "/dev/vda")]));
        // Brackets in the disk's own name.
        assert_eq!(captures(p, "MAN was installed on Disk (USB) (/dev/sdb)."), Some(vec![("disk", "Disk (USB)"), ("path", "/dev/sdb")]));
        assert_eq!(captures("Snapshot “{name}” created.", "Snapshot “Před “hrou”” created."), Some(vec![("name", "Před “hrou”")]));
        assert_eq!(captures("“{disk}” is erased.", "The partition was erased."), None);
        assert_eq!(captures("MAN is ready.", "MAN is ready."), Some(vec![]));
        assert_eq!(captures("MAN is ready.", "MAN is ready. More"), None);
    }

    #[test]
    fn snapshot_names() {
        let words = [("Before restore", "Před obnovením"), ("Before update", "Před aktualizací"), ("Daily snapshot", "Denní snímek"),
            ("The system will be restored to “{name}” when you restart.", "Po restartu se systém obnoví do stavu „{name}“.")];
        let cat: Catalog = words.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        *CATALOG.write().unwrap() = Some(Box::leak(Box::new(cat)));
        assert_eq!(snapshot_name("Before restoring Daily snapshot"), "Před obnovením: Denní snímek");
        assert_eq!(snapshot_name("Before update to MAN 10 TEST 14"), "Před aktualizací: MAN 10 TEST 14");
        assert_eq!(snapshot_name("Fresh installation"), "Fresh installation"); // not in this catalog
        assert_eq!(snapshot_name("Moje {name}"), "Moje {name}");
        assert_eq!(tr_dyn("The system will be restored to “Daily snapshot” when you restart."), "Po restartu se systém obnoví do stavu „Denní snímek“.");
        *CATALOG.write().unwrap() = None;
        assert_eq!(snapshot_name("Before restoring Daily snapshot"), "Before restoring Daily snapshot");
    }

    #[test]
    fn fills_names_once() {
        assert_eq!(fill_captures("Na {disk} ({path}) je MAN.", &[("disk", "{path}"), ("path", "/dev/vda")]), "Na {path} (/dev/vda) je MAN.");
    }

    /// Every sentence of the helper listed here still exists in its source.
    #[test]
    fn helper_still_says_them() {
        let src = [include_str!("../../man-backend/src/oobe.rs"), include_str!("../../man-backend/src/install.rs"), include_str!("../../man-backend/src/main.rs"),
            include_str!("../../man-backend/src/snapshots.rs"), include_str!("../../man-backend/src/update.rs"), include_str!("../../man-backend/src/diskops.rs")].concat();
        for m in HELPER_MESSAGES {
            let mut code = String::new();
            let mut rest = *m;
            while let Some((a, b)) = rest.split_once('{') {
                code.push_str(a);
                code.push_str("{}");
                rest = b.split_once('}').unwrap().1;
            }
            code.push_str(rest);
            assert!(src.contains(&format!("\"{code}\"")), "{m}");
        }
    }
}
