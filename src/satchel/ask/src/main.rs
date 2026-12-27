//! MAN's question windows for Satchels. They run outside the sandbox, so an app
//! can neither draw over them nor press their buttons.
//!
//! satchel-ask permission internet|notifications REASON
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
}

fn question(kind: &str, arg: &str, more: &str) -> Option<Question> {
    let (name, developer) = (var("SATCHEL_ASK_NAME"), var("SATCHEL_ASK_DEVELOPER"));
    let says = |s: &str| if s.is_empty() { String::new() } else { format!("The app says: “{s}”") };
    Some(match (kind, arg) {
        ("permission", "internet") => Question {
            icon: "network-wireless-symbolic",
            title: format!("Allow “{name}” to use the internet?"),
            says: says(more),
            note: "You can change this later in Settings.".into(),
            yes: "Allow",
            no: "Don’t Allow",
        },
        ("permission", "notifications") => Question {
            icon: "preferences-system-notifications-symbolic",
            title: format!("Allow “{name}” to send notifications?"),
            says: says(more),
            note: "You can change this later in Settings.".into(),
            yes: "Allow",
            no: "Don’t Allow",
        },
        ("first", key) => Question {
            icon: "security-medium-symbolic",
            title: format!("Open “{name}” for the first time?"),
            says: format!("It says it was made by {developer}. MAN cannot check this."),
            note: format!("The app runs in a sandbox and cannot see your files.\nDeveloper key: {key}"),
            yes: "Open",
            no: "Cancel",
        },
        ("url", address) => Question {
            icon: "web-browser-symbolic",
            title: format!("“{name}” wants to open a web page"),
            says: address.into(),
            note: "It opens in your browser.".into(),
            yes: "Open",
            no: "Cancel",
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
    let app_icon = if icon.is_empty() { gtk::Image::from_icon_name("application-x-executable") } else { gtk::Image::from_file(&icon) };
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

    let handle = gtk::WindowHandle::builder().child(&column).build();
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
    let app = adw::Application::new(Some("com.man.SatchelAsk"), gio::ApplicationFlags::NON_UNIQUE);
    let done = Rc::new(Cell::new(false));
    app.connect_activate(glib::clone!(#[strong] done, move |app| {
        let css = gtk::CssProvider::new();
        css.load_from_string(".satchel-badge { background: var(--accent-bg-color); color: var(--accent-fg-color); border-radius: 99px; padding: 6px; }");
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
