//! MAN's question windows for Satchels. They run outside the sandbox, so an app
//! can neither draw over them nor press their buttons.
//!
//! satchel-ask permission WHAT REASON
//! satchel-ask add FILE.satch | thumbnail FILE.satch OUT.png SIZE
//! satchel-ask first FINGERPRINT | url ADDRESS | open TYPES | save NAME
//!
//! Prints "allow" or "deny", or the chosen path. Exit code 1: closed without an answer.
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::Cell;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::rc::Rc;

fn var(k: &str) -> String {
    std::env::var(k).unwrap_or_default()
}

fn finish(app: &adw::Application, done: &Rc<Cell<bool>>, answer: &[u8]) {
    if !done.replace(true) {
        let _ = std::io::stdout().write_all(answer);
        let _ = std::io::stdout().flush();
    }
    app.quit();
}

struct Question {
    icon: &'static str,
    title: String,
    /// The app's own words, marked as such.
    says: String,
    note: String,
    yes: &'static str,
    no: &'static str,
    /// Another icon than the asking app's.
    picture: Option<gtk::gdk::Texture>,
}

/// The icon inside a .satch, drawn at this size.
fn pixels(o: satchel_format::Opened, size: i32) -> Option<gtk::gdk_pixbuf::Pixbuf> {
    let (_, bytes) = o.icon().ok()??;
    let s = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(bytes));
    gtk::gdk_pixbuf::Pixbuf::from_stream_at_scale(&s, size, size, true, gio::Cancellable::NONE).ok()
}

fn picture(o: satchel_format::Opened, size: i32) -> Option<gtk::gdk::Texture> {
    let png = pixels(o, size)?.save_to_bufferv("png", &[]).ok()?;
    gtk::gdk::Texture::from_bytes(&glib::Bytes::from_owned(png)).ok()
}

fn question(kind: &str, arg: &str, more: &str) -> Option<Question> {
    let (name, developer) = (var("SATCHEL_ASK_NAME"), var("SATCHEL_ASK_DEVELOPER"));
    let says = |s: &str| if s.is_empty() { String::new() } else { format!("The app says: “{s}”") };
    Some(match (kind, arg) {
        ("permission", what) => {
            let (icon, does) = match what {
                "internet" => ("network-wireless-symbolic", "use the internet"),
                "notifications" => ("preferences-system-notifications-symbolic", "send notifications"),
                "microphone" => ("audio-input-microphone-symbolic", "use the microphone"),
                "camera" => ("camera-photo-symbolic", "use the camera"),
                "shortcuts" => ("input-keyboard-symbolic", "react to its own keys everywhere"),
                "developer" => ("applications-engineering-symbolic", "make and run apps"),
                _ => return None,
            };
            Question { icon, title: format!("Allow “{name}” to {does}?"), says: says(more), note: if what == "developer" { "It gets the folder Atelier in your home folder and sees no other files of yours. Every app you make runs in its own sandbox.".into() } else { "You can change this later in Settings.".into() }, yes: "Allow", no: "Don’t Allow", picture: None }
        }
        ("add", file) => {
            let o = satchel_format::Opened::open(std::path::Path::new(file)).ok()?;
            let m = &o.header.manifest;
            let p = &m.permissions;
            let asks: Vec<&str> = [(p.internet.is_some(), "internet"), (p.notifications.is_some(), "notifications"), (p.microphone.is_some(), "microphone"), (p.camera.is_some(), "camera"), (p.shortcuts.is_some(), "own keys"), (p.developer.is_some(), "making and running apps")].iter().filter(|a| a.0).map(|a| a.1).collect();
            let asks = if asks.is_empty() { "It asks for nothing.".into() } else { format!("It may ask for: {}.", asks.join(", ")) };
            Question {
                icon: "list-add-symbolic",
                title: format!("Add “{}” to your Satchels?", m.name),
                says: if m.summary.is_empty() { format!("Version {}", m.version) } else { m.summary.clone() },
                note: if satchel_format::is_own(&o.key) {
                    format!("Made and signed by MAN Corporation.\n{asks}\nIt runs in a sandbox and cannot see your files{}.", if p.developer.is_some() { ", only the folder Atelier" } else { "" })
                } else {
                    format!("It says it was made by {}. MAN cannot check this.\n{asks}\nIt runs in a sandbox and cannot see your files.", m.developer)
                },
                yes: "Add",
                no: "Cancel",
                picture: picture(o, 144),
            }
        }
        ("first", key) => Question {
            icon: "security-medium-symbolic",
            title: format!("Open “{name}” for the first time?"),
            says: format!("It says it was made by {developer}. MAN cannot check this."),
            note: format!("The app runs in a sandbox and cannot see your files.\nDeveloper key: {key}"),
            yes: "Open",
            no: "Cancel",
            picture: None,
        },
        ("url", address) => Question {
            icon: "web-browser-symbolic",
            title: format!("“{name}” wants to open a web page"),
            says: address.into(),
            note: "It opens in your browser.".into(),
            yes: "Open",
            no: "Cancel",
            picture: None,
        },
        _ => return None,
    })
}

fn show(app: &adw::Application, q: &Question, done: &Rc<Cell<bool>>) {
    let label = |text: &str, class: &str| {
        let l = gtk::Label::builder().label(text).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).max_width_chars(36).justify(gtk::Justification::Center).build();
        l.add_css_class(class);
        l
    };
    let picture = gtk::Overlay::builder().halign(gtk::Align::Center).build();
    let icon = var("SATCHEL_ASK_ICON");
    let app_icon = match (&q.picture, icon.is_empty()) {
        (Some(p), _) => gtk::Image::from_paintable(Some(p)),
        (None, false) => gtk::Image::from_file(&icon),
        (None, true) => gtk::Image::from_icon_name("satchel-app"),
    };
    app_icon.set_pixel_size(72);
    picture.set_child(Some(&app_icon));
    let badge = gtk::Image::builder().icon_name(q.icon).pixel_size(16).halign(gtk::Align::End).valign(gtk::Align::End).css_classes(["satchel-badge"]).build();
    picture.add_overlay(&badge);

    let (yes, no) = (gtk::Button::with_label(q.yes), gtk::Button::with_label(q.no));
    let buttons = gtk::Box::builder().spacing(10).homogeneous(true).margin_top(10).build();
    for b in [&no, &yes] {
        b.add_css_class("pill");
        b.set_hexpand(true);
        buttons.append(b);
    }
    yes.add_css_class("suggested-action");

    let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).margin_top(26).margin_bottom(22).margin_start(26).margin_end(26).build();
    column.append(&picture);
    column.append(&label(&q.title, "title-3"));
    if !q.says.is_empty() {
        column.append(&label(&q.says, "body"));
    }
    let note = label(&q.note, "caption");
    note.add_css_class("dim-label");
    column.append(&note);
    column.append(&buttons);

    let handle = gtk::WindowHandle::builder().child(&column).css_classes(["satchel-question"]).build();
    let window = adw::ApplicationWindow::builder().application(app).title(&q.title).content(&handle).default_width(380).resizable(false).build();
    // Enter or a click meant for another window must not allow anything:
    // the harmless button has the focus, and "yes" wakes up after a moment.
    window.set_default_widget(Some(&no));
    gtk::prelude::GtkWindowExt::set_focus(&window, Some(&no));
    yes.set_sensitive(false);
    glib::timeout_add_local_once(std::time::Duration::from_millis(600), glib::clone!(#[weak] yes, move || yes.set_sensitive(true)));

    yes.connect_clicked(glib::clone!(#[weak] app, #[strong] done, move |_| finish(&app, &done, b"allow")));
    no.connect_clicked(glib::clone!(#[weak] app, #[strong] done, move |_| finish(&app, &done, b"deny")));
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(glib::clone!(#[weak] window, #[upgrade_or] glib::Propagation::Proceed, move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape {
            window.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    }));
    window.add_controller(keys);
    window.present();
}

fn choose(app: &adw::Application, save: bool, arg: &str, done: &Rc<Cell<bool>>) {
    let name = var("SATCHEL_ASK_NAME");
    let title = if save { format!("Save from “{name}”") } else { format!("Choose a file for “{name}”") };
    let dialog = gtk::FileDialog::builder().title(title).modal(true).build();
    if save {
        dialog.set_initial_name(Some(arg));
    } else if !arg.is_empty() {
        let filter = gtk::FileFilter::new();
        arg.split(',').for_each(|t| filter.add_suffix(t));
        let list = gio::ListStore::new::<gtk::FileFilter>();
        list.append(&filter);
        dialog.set_filters(Some(&list));
    }
    let hold = app.hold();
    let end = glib::clone!(#[weak] app, #[strong] done, move |r: Result<gio::File, glib::Error>| {
        let _hold = &hold;
        match r.ok().and_then(|f| f.path()) {
            Some(p) => finish(&app, &done, p.as_os_str().as_bytes()),
            None => app.quit(),
        }
    });
    if save {
        dialog.save(None::<&gtk::Window>, gio::Cancellable::NONE, end);
    } else {
        dialog.open(None::<&gtk::Window>, gio::Cancellable::NONE, end);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |i: usize| args.get(i).cloned().unwrap_or_default();
    let (kind, arg, more) = (get(0), get(1), get(2));
    if kind == "thumbnail" {
        let p = satchel_format::Opened::open(std::path::Path::new(&arg)).ok().and_then(|o| pixels(o, get(3).parse().ok().filter(|s| (1..=1024).contains(s))?));
        std::process::exit(if p.is_some_and(|p| p.savev(&more, "png", &[]).is_ok()) { 0 } else { 1 });
    }
    let app = adw::Application::new(Some("com.man.SatchelAsk"), gio::ApplicationFlags::NON_UNIQUE);
    let done = Rc::new(Cell::new(false));
    app.connect_activate(glib::clone!(#[strong] done, move |app| {
        let css = gtk::CssProvider::new();
        css.load_from_string(".satchel-badge { background: var(--accent-bg-color); color: var(--accent-fg-color); border-radius: 99px; padding: 6px; } .satchel-question { background: rgb(14 22 40 / 58%); border-radius: 20px; } .satchel-question .dim-label { opacity: 0.8; }");
        // MAN's window glass is dark navy in the light look too.
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
        gtk::style_context_add_provider_for_display(&gtk::gdk::Display::default().unwrap(), &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        match kind.as_str() {
            "open" | "save" => choose(app, kind == "save", &arg, &done),
            _ => match question(&kind, &arg, &more) {
                Some(q) => show(app, &q, &done),
                None => app.quit(),
            },
        }
    }));
    app.run_with_args::<&str>(&[]);
    std::process::exit(if done.get() { 0 } else { 1 });
}
