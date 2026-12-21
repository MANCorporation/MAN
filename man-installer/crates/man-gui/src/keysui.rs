//! MAN shortcut keys in MAN Setup: the "Your Shortcut Key" and "Your Super Key" pages'
//! parts. The keys themselves are man-keysd's (src/man-keys in MAN's repository): it
//! listens on /run/man-keys.sock; MAN Setup asks it what was detected (`info`) and
//! tries each choice at once (`preview`); the system helper saves the result
//! (`man-keys set`). Without man-keysd (older systems) the pages are skipped.
use crate::i18n::tr;
use crate::ui::*;
use adw::prelude::*;
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::rc::Rc;
use std::time::Duration;

pub const SOCKET: &str = "/run/man-keys.sock";

pub const CSS: &str = r#"
.key-card {
  padding: 16px 12px 14px 12px; border-radius: 20px;
  background: alpha(currentColor, 0.04);
  box-shadow: inset 0 0 0 1px alpha(currentColor, 0.08);
  transition: box-shadow 260ms ease, background 260ms ease, transform 420ms cubic-bezier(0.34, 1.56, 0.64, 1);
}
.key-card:hover { background: alpha(currentColor, 0.07); }
.key-card:active { transform: scale(0.97); }
.key-card:checked {
  background: alpha(var(--accent-bg-color), 0.10);
  box-shadow: inset 0 0 0 3px var(--accent-bg-color), 0 6px 18px alpha(var(--accent-bg-color), 0.25);
}
.key-card:disabled { opacity: 0.45; }
.key-card-title { font-weight: 800; font-size: 1.15em; }
.key-card-badge { font-size: 0.8em; font-weight: 700; color: var(--accent-color); }
.keycap {
  min-width: 34px; min-height: 30px; padding: 0 6px; border-radius: 8px;
  background: linear-gradient(to bottom, #ffffff, #eceef3);
  color: #2a2d34; font-weight: 700; font-size: 0.78em;
  box-shadow: 0 2px 0 alpha(black, 0.20), 0 0 0 1px alpha(black, 0.13);
  transition: transform 320ms cubic-bezier(0.34, 1.56, 0.64, 1), background 220ms ease, color 220ms ease, box-shadow 220ms ease-out;
}
.keycap.space { min-width: 70px; }
.keycap.big { min-width: 64px; min-height: 56px; border-radius: 12px; font-size: 1.05em; }
.keycap.lit {
  background: linear-gradient(to bottom, mix(var(--accent-bg-color), white, 0.25), var(--accent-bg-color));
  color: white;
  box-shadow: 0 2px 0 alpha(black, 0.25), 0 0 0 1px alpha(black, 0.10), 0 0 18px alpha(var(--accent-bg-color), 0.65);
}
.keycap.pressed { transform: translateY(3px) scale(0.94); box-shadow: 0 0 0 alpha(black, 0.2), 0 0 0 1px alpha(black, 0.15); }
.key-plus { font-weight: 800; font-size: 1.3em; opacity: 0.5; }
.key-bubble {
  background: var(--accent-bg-color); color: white; font-weight: 700;
  padding: 6px 14px; border-radius: 99px;
  box-shadow: 0 6px 16px alpha(var(--accent-bg-color), 0.40);
}
.key-demo {
  padding: 18px; border-radius: 22px;
  background: alpha(currentColor, 0.035);
  box-shadow: inset 0 0 0 1px alpha(currentColor, 0.06);
}
.key-detected {
  padding: 6px 14px; border-radius: 99px; font-weight: 700;
  background: alpha(var(--accent-bg-color), 0.14); color: var(--accent-color);
}
.key-launcher-tile { min-width: 14px; min-height: 14px; border-radius: 4px; background: alpha(var(--accent-bg-color), 0.75); }
"#;

/// What man-keysd says: the saved (or default) choice and what it found.
#[derive(Clone, Debug, Default)]
pub struct Info {
    pub shortcut: String,
    pub superkey: String,
    pub mac_keyboard: bool,
    pub apple: bool,
}

fn ask(request: &str) -> Option<String> {
    let mut s = UnixStream::connect(SOCKET).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(10))).ok()?;
    s.write_all(format!("{request}\n").as_bytes()).ok()?;
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).ok()?;
    Some(line.trim().to_string())
}

/// None when man-keysd is not there (then MAN Setup skips the pages).
pub fn info() -> Option<Info> {
    let line = ask("info")?;
    let v: serde_json::Value = serde_json::from_str(&line).ok()?;
    let key = |k: &str, d: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or(d).to_string();
    Some(Info {
        shortcut: key("shortcut", "ctrl"),
        superkey: key("super", "super"),
        mac_keyboard: v.get("mac_keyboard").and_then(|x| x.as_bool()).unwrap_or(false),
        apple: v.get("apple").and_then(|x| x.as_bool()).unwrap_or(false),
    })
}

/// Use these keys now (not saved): the person can try them on the page.
pub fn preview(shortcut: &str, superkey: &str) {
    let req = format!("preview {shortcut} {superkey}");
    std::thread::spawn(move || {
        let _ = ask(&req);
    });
}

/// The key's name as printed on this keyboard.
pub fn key_label(key: &str, mac: bool) -> &'static str {
    match (key, mac) {
        ("ctrl", true) => "control",
        ("ctrl", false) => "Ctrl",
        ("alt", true) => "⌥ option",
        ("alt", false) => "Alt",
        (_, true) => "⌘",
        (_, false) => "❖",
    }
}

pub fn key_title(key: &str, mac: bool) -> &'static str {
    match (key, mac) {
        ("ctrl", _) => "Ctrl",
        ("alt", true) => tr("Option"),
        ("alt", false) => "Alt",
        (_, true) => tr("Command"),
        (_, false) => tr("Super"),
    }
}

fn keycap(text: &str) -> gtk::Label {
    let l = gtk::Label::builder().label(text).valign(gtk::Align::Center).build();
    l.add_css_class("keycap");
    l
}

/// The bottom left corner of a keyboard (Ctrl, Super/Option, Alt/Command, space) with one key lit.
fn mini_keyboard(lit: &str, mac: bool) -> gtk::Box {
    let row = gtk::Box::builder().spacing(4).halign(gtk::Align::Center).build();
    // PC: Ctrl ❖ Alt; Mac: control ⌥ ⌘.
    let order: [&str; 3] = if mac { ["ctrl", "alt", "super"] } else { ["ctrl", "super", "alt"] };
    for k in order {
        let cap = keycap(key_label(k, mac).split(' ').next().unwrap_or(""));
        if k == lit {
            cap.add_css_class("lit");
        }
        row.append(&cap);
    }
    let space = keycap("");
    space.add_css_class("space");
    row.append(&space);
    row
}

/// A choice card: the keyboard with the key lit, its name, a line about it, and a badge.
pub fn card(key: &str, mac: bool, subtitle: &str, badge: Option<&str>) -> gtk::ToggleButton {
    let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).build();
    b.append(&mini_keyboard(key, mac));
    b.append(&label(key_title(key, mac), &["key-card-title"]));
    let sub = label(subtitle, &["caption", "dim-label"]);
    sub.set_wrap(true);
    sub.set_justify(gtk::Justification::Center);
    sub.set_max_width_chars(18);
    b.append(&sub);
    let badge_label = label(badge.unwrap_or(""), &["key-card-badge"]);
    badge_label.set_visible(badge.is_some());
    b.append(&badge_label);
    let t = gtk::ToggleButton::builder().child(&b).hexpand(true).build();
    t.add_css_class("key-card");
    t.update_property(&[gtk::accessible::Property::Label(key_title(key, mac))]);
    t
}

/// "Mac keyboard detected" pill.
pub fn detected_badge(info: &Info) -> Option<gtk::Box> {
    if !info.mac_keyboard && !info.apple {
        return None;
    }
    let b = gtk::Box::builder().spacing(8).halign(gtk::Align::Center).build();
    b.add_css_class("key-detected");
    b.append(&gtk::Image::from_icon_name("input-keyboard-symbolic"));
    b.append(&gtk::Label::new(Some(if info.apple { tr("This is a Mac: Command is chosen for you") } else { tr("Mac keyboard detected: Command is chosen for you") })));
    Some(b)
}

/// The animated demo: [key] + [C] → "Copied", [key] + [V] → "Pasted", [key] + [Z] → "Undone"
/// (shortcut page), or a tap → the launcher, two taps → Activities, [key] + [1] → Desktop 1
/// (Super key page). `key` gives the key to show; the demo runs while the widget is mapped.
pub struct Demo {
    pub widget: gtk::Box,
    key_cap: gtk::Label,
    pub bubble: gtk::Label,
}

impl Demo {
    pub fn set_key(&self, text: &str) {
        self.key_cap.set_label(text);
    }

    /// Show the bubble with this text (also used when the person tries a shortcut).
    pub fn pop(&self, text: &str) {
        pop_bubble(&self.bubble, text);
    }
}

fn pop_bubble(bubble: &gtk::Label, text: &str) {
    bubble.set_label(text);
    let a = adw::SpringAnimation::new(bubble, 0.0, 1.0, adw::SpringParams::new(0.55, 1.0, 260.0), adw::PropertyAnimationTarget::new(bubble, "opacity"));
    a.set_clamp(true);
    a.play();
    // Rise a little as it appears.
    let m = adw::SpringAnimation::new(bubble, 14.0, 0.0, adw::SpringParams::new(0.5, 1.0, 260.0), adw::CallbackAnimationTarget::new({
        let b = bubble.downgrade();
        move |v| {
            if let Some(b) = b.upgrade() {
                b.set_margin_top(v.max(0.0) as i32);
                b.set_margin_bottom((14.0 - v).max(0.0) as i32);
            }
        }
    }));
    m.play();
}

pub fn demo(super_page: bool) -> Demo {
    let widget = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).halign(gtk::Align::Fill).build();
    widget.add_css_class("key-demo");
    let row = gtk::Box::builder().spacing(10).halign(gtk::Align::Center).build();
    let key_cap = keycap("");
    key_cap.add_css_class("big");
    key_cap.add_css_class("lit");
    let plus = label("+", &["key-plus"]);
    let letter = keycap("C");
    letter.add_css_class("big");
    row.append(&key_cap);
    row.append(&plus);
    row.append(&letter);
    // The launcher grid that pops up on the Super key page.
    let grid = gtk::Grid::builder().row_spacing(3).column_spacing(3).valign(gtk::Align::Center).margin_start(14).build();
    for i in 0..9 {
        let t = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        t.add_css_class("key-launcher-tile");
        grid.attach(&t, i % 3, i / 3, 1, 1);
    }
    grid.set_opacity(0.0);
    if super_page {
        row.append(&grid);
    }
    widget.append(&row);
    let bubble = label("", &["key-bubble"]);
    bubble.set_halign(gtk::Align::Center);
    bubble.set_opacity(0.0);
    bubble.set_margin_bottom(14);
    widget.append(&bubble);

    // Steps: (letter shown or None for a tap, taps, bubble text).
    let steps: Vec<(Option<&'static str>, u32, &'static str)> = if super_page {
        vec![(None, 1, tr("Launcher")), (None, 2, tr("Activities")), (Some("1"), 1, tr("Desktop 1"))]
    } else {
        vec![(Some("C"), 1, tr("Copied")), (Some("V"), 1, tr("Pasted")), (Some("Z"), 1, tr("Undone"))]
    };
    let step = Rc::new(Cell::new(0usize));
    let running = Rc::new(RefCell::new(None::<glib::SourceId>));
    let tick = {
        let (key_cap, letter, plus, bubble, grid, step) = (key_cap.clone(), letter.clone(), plus.clone(), bubble.clone(), grid.clone(), step.clone());
        move || {
            let (ltr, taps, text) = steps[step.get() % steps.len()];
            step.set(step.get() + 1);
            letter.set_visible(ltr.is_some());
            plus.set_visible(ltr.is_some());
            if let Some(l) = ltr {
                letter.set_label(l);
            }
            bubble.set_opacity(0.0);
            grid.set_opacity(0.0);
            for n in 0..taps {
                let start = 250 + n * 330;
                let (k, l) = (key_cap.clone(), letter.clone());
                glib::timeout_add_local_once(Duration::from_millis(start as u64), move || {
                    k.add_css_class("pressed");
                    if l.is_visible() {
                        l.add_css_class("pressed");
                        l.add_css_class("lit");
                    }
                });
                let (k, l) = (key_cap.clone(), letter.clone());
                glib::timeout_add_local_once(Duration::from_millis(start as u64 + 200), move || {
                    k.remove_css_class("pressed");
                    l.remove_css_class("pressed");
                });
            }
            let (b, g, l) = (bubble.clone(), grid.clone(), letter.clone());
            let shown = 250 + taps * 330 + 60;
            glib::timeout_add_local_once(Duration::from_millis(shown as u64), move || {
                pop_bubble(&b, text);
                if ltr.is_none() {
                    let a = adw::SpringAnimation::new(&g, 0.0, 1.0, adw::SpringParams::new(0.6, 1.0, 220.0), adw::PropertyAnimationTarget::new(&g, "opacity"));
                    a.set_clamp(true);
                    a.play();
                }
            });
            glib::timeout_add_local_once(Duration::from_millis(1900), move || l.remove_css_class("lit"));
        }
    };
    let tick = Rc::new(tick);
    {
        let (running, tick) = (running.clone(), tick.clone());
        widget.connect_map(move |_| {
            tick();
            let tick = tick.clone();
            *running.borrow_mut() = Some(glib::timeout_add_local(Duration::from_millis(2600), move || {
                tick();
                glib::ControlFlow::Continue
            }));
        });
    }
    widget.connect_unmap(move |_| {
        if let Some(id) = running.borrow_mut().take() {
            id.remove();
        }
    });
    Demo { widget, key_cap, bubble }
}
