//! What MAN says about Satchels, in the user's language.
//!
//! `texts.txt` has one line for each language, "cs: first|second|…", in the order of
//! the English line. It is written by dev-tools/i18n/new-satchel.py.
use satchel_format::Problem;

static TEXTS: &str = include_str!("texts.txt");

fn line(lang: &str) -> Option<&'static str> {
    TEXTS.lines().find_map(|l| l.split_once(": ").filter(|(c, _)| *c == lang)).map(|(_, r)| r)
}

/// The language of the session, as gettext finds it.
fn chosen(var: impl Fn(&str) -> Option<String>) -> Option<&'static str> {
    let set = |k: &str| var(k).filter(|v| !v.is_empty());
    let locale = set("LC_ALL").or_else(|| set("LC_MESSAGES")).or_else(|| set("LANG"))?;
    if matches!(locale.split('.').next(), Some("C" | "POSIX")) {
        return None;
    }
    let wanted = set("LANGUAGE").map(|l| format!("{l}:{locale}")).unwrap_or(locale);
    wanted.split(':').find_map(|w| {
        let w = w.split(['.', '@']).next()?;
        let w = match w {
            "zh_HK" | "zh_MO" => "zh_TW",
            "zh" | "zh_SG" => "zh_CN",
            "no" | "nn" | "nb_NO" | "nn_NO" => "nb",
            _ => w,
        };
        line(w).or_else(|| line(w.split('_').next()?))
    })
}

fn find(line: Option<&'static str>, en: &str) -> Option<&'static str> {
    let i = self::line("en")?.split('|').position(|e| e == en)?;
    line?.split('|').nth(i)
}

fn session() -> Option<&'static str> {
    chosen(|k| std::env::var(k).ok())
}

/// `en` in the user's language, or `en` itself.
pub fn t(en: &str) -> String {
    find(session(), en).unwrap_or(en).to_owned()
}

/// Is it said in the user's language, also when that is English?
pub fn knows(en: &str) -> bool {
    let lang = session();
    lang.is_none() || lang == line("en") || find(lang, en).is_some()
}

/// Like `t`, with the values for "{n}" and so on. A value is never looked into.
pub fn fill(en: &str, values: &[(&str, &str)]) -> String {
    let text = t(en);
    let (mut out, mut rest) = (String::new(), text.as_str());
    while let Some((before, after)) = rest.split_once('{') {
        out += before;
        rest = after;
        match after.split_once('}').and_then(|(k, r)| values.iter().find(|v| v.0 == k).map(|v| (v.1, r))) {
            Some((v, r)) => (out, rest) = (out + v, r),
            None => out.push('{'),
        }
    }
    out + rest
}

/// A problem for the user: in their language where MAN has it, else as it is.
pub fn problem(p: &Problem) -> String {
    say(session(), p)
}

fn say(lang: Option<&'static str>, p: &Problem) -> String {
    const DAMAGED: &str = "This Satchel is damaged or was changed.";
    // Its reason in brackets is for developers.
    let message = if p.message.starts_with(DAMAGED.trim_end_matches('.')) { DAMAGED } else { &p.message };
    match (find(lang, message), find(lang, &p.fix)) {
        (Some(m), Some(f)) => format!("{m} {f}"),
        // Better one language than two: the message says what matters.
        (Some(m), None) => m.to_owned(),
        _ => format!("{} {}", p.message, p.fix),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(vars: &[(&str, &str)]) -> Option<&'static str> {
        chosen(|k| vars.iter().find(|v| v.0 == k).map(|v| v.1.to_owned()))
    }

    #[test]
    fn every_language_is_whole() {
        let holes = |t: &str| {
            let mut h: Vec<_> = t.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|p| p.0.to_owned()).collect();
            h.sort();
            h
        };
        let en: Vec<_> = line("en").unwrap().split('|').collect();
        assert_eq!(TEXTS.lines().count(), 72);
        for l in TEXTS.lines() {
            let (lang, texts) = l.split_once(": ").unwrap();
            let texts: Vec<_> = texts.split('|').collect();
            assert_eq!(texts.len(), en.len(), "{lang}");
            for (e, t) in en.iter().zip(&texts) {
                assert!(!t.trim().is_empty(), "{lang}: {e}");
                assert_eq!(holes(e), holes(t), "{lang}: {t}");
            }
        }
    }

    #[test]
    fn languages() {
        assert_eq!(with(&[("LANG", "cs_CZ.UTF-8")]), line("cs"));
        assert_eq!(with(&[("LANG", "pt_BR.UTF-8")]), line("pt_BR"));
        assert_eq!(with(&[("LANG", "pt_PT.UTF-8")]), line("pt"));
        assert_eq!(with(&[("LANG", "sr_RS@latin")]), line("sr"));
        assert_eq!(with(&[("LANG", "zh_HK.UTF-8")]), line("zh_TW"));
        assert_eq!(with(&[("LANG", "en_US.UTF-8")]), line("en"));
        assert_eq!(with(&[("LANG", "en_US.UTF-8"), ("LANGUAGE", "de:fr")]), line("de"));
        assert_eq!(with(&[("LANG", "de_DE.UTF-8"), ("LC_ALL", "C.UTF-8")]), None);
        assert_eq!(with(&[]), None);
        assert!(line("cs").is_some() && line("nb").is_some() && line("xx").is_none());
    }

    #[test]
    fn problems() {
        let cs = line("cs");
        let p = Problem::new("This Satchel is damaged or was changed (signature).", "Download it again from its developer.");
        assert!(say(cs, &p).starts_with("Tento Satchel je poškozený"));
        assert!(!say(cs, &p).contains("signature"));
        assert_eq!(say(None, &p), "This Satchel is damaged or was changed (signature). Download it again from its developer.");
        let odd = Problem::new("disk: full", "Clean up.");
        assert_eq!(say(cs, &odd), "disk: full Clean up.");
        // Every problem a user can meet has a translation; the words must stay the same as in the code.
        for f in ["This app was not made for this computer's processor.", "This app comes from a different developer than the one you had.", "This is not a Satchel, or it was made for a newer MAN.", "Update MAN, or download the app again."] {
            assert!(find(cs, f).is_some(), "{f}");
        }
    }

    #[test]
    fn values_are_not_looked_into() {
        assert_eq!(fill("{a} and {b} {c}", &[("a", "{b}"), ("b", "x")]), "{b} and x {c}");
    }
}
