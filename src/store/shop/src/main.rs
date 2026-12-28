//! satchel-store [ID | satchel:ID]: the Satchel Store, or one app in it.
//! satchel-store --check: without a window: updates, and apps that were withdrawn.
use adw::prelude::*;
use gtk::{gio, glib};
use satchel_format::CATEGORIES;
use satchel_text::{fill, t};
use shop::shop::Shop;
use shop::{data, look, pages};
use std::cell::RefCell;
use std::rc::Rc;

const ID: &str = "com.man.SatchelStore";

fn quoted(s: &str) -> String {
    serde_json::to_string(s).unwrap()
}

fn notify(title: &str, body: &str) {
    let body = body.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let _ = std::process::Command::new("gdbus")
        .args(["call", "--session", "--dest", "org.freedesktop.Notifications", "--object-path", "/org/freedesktop/Notifications", "--method", "org.freedesktop.Notifications.Notify"])
        .args([quoted(&t("Satchel Store")), "uint32 0".into(), quoted(ID), quoted(title), quoted(&body), "@as []".into(), format!("{{\"desktop-entry\": <\"{ID}\">}}"), "int32 -1".into()])
        .stdout(std::process::Stdio::null())
        .status();
}

/// Run now and then by the user's session.
fn check() -> i32 {
    let have = data::installed();
    if have.is_empty() {
        return 0;
    }
    let list = match data::new_list() {
        Ok(l) => l,
        Err(p) => {
            eprintln!("satchel-store: {p}");
            return 1;
        }
    };
    let notes = data::notes();
    for (id, why) in list.withdrawn.iter().filter(|(id, _)| have.contains_key(*id) && !notes.told.contains(id)) {
        notify(&fill("{n} was taken out of the store. Better remove it.", &[("n", &have[id].manifest.name)]), why);
        data::change_notes(|n| n.told.push(id.clone()));
    }
    let new: Vec<_> = list.apps.iter().filter(|a| !list.withdrawn.contains_key(&a.id) && have.get(&a.id).is_some_and(|i| data::has_update(a, i))).collect();
    if new.is_empty() {
        return 0;
    }
    let mut names = Vec::new();
    for a in new {
        if notes.by_hand {
            names.push(a.name.clone());
        } else {
            match data::get(a, |_| {}) {
                Ok(()) => names.push(a.name.clone()),
                Err(p) => eprintln!("satchel-store: {}: {p}", a.name),
            }
        }
    }
    if !names.is_empty() {
        notify(&t(if notes.by_hand { "Updates for your apps" } else { "Your apps were updated" }), &names.join(", "));
    }
    0
}

#[derive(Clone, Copy)]
enum Place {
    Discover,
    Mine,
    Kind(&'static str),
}

fn build(app: &adw::Application) -> Rc<Shop> {
    look::css();
    let window = adw::ApplicationWindow::builder().application(app).title(t("Satchel Store")).default_width(1180).default_height(800).width_request(760).height_request(480).icon_name(ID).css_classes(["background", "csd", "store"]).build();
    if !look::on_man() {
        window.add_css_class("plain");
    }
    let shop = Shop::new(&window);
    if let Some(l) = data::known_list() {
        shop.list.replace(Rc::new(l));
    }

    let side = look::column(6);
    side.set_width_request(224);
    let find = gtk::SearchEntry::builder().placeholder_text(t("Search")).margin_start(12).margin_end(12).margin_top(12).margin_bottom(6).build();
    side.append(&gtk::WindowHandle::builder().child(&find).build());
    let rows = gtk::ListBox::builder().css_classes(["side"]).build();
    let places: Rc<RefCell<Vec<Place>>> = Rc::default();
    let count = look::label("", "count");
    let add = |place, name: &str, icon: &str, end: Option<&gtk::Label>| {
        let b = look::row(12);
        b.set_margin_start(8);
        b.append(&gtk::Image::from_icon_name(icon));
        let l = look::label(&t(name), "");
        l.set_hexpand(true);
        b.append(&l);
        if let Some(e) = end {
            e.set_valign(gtk::Align::Center);
            b.append(e);
        }
        rows.append(&b);
        places.borrow_mut().push(place);
    };
    add(Place::Discover, "Discover", "starred-symbolic", None);
    add(Place::Mine, "My Apps", "folder-download-symbolic", Some(&count));
    for (c, _) in CATEGORIES {
        let (name, icon) = pages::kind(c);
        add(Place::Kind(c), name, icon, None);
    }
    rows.set_header_func(|r, _| if r.index() == 2 && r.header().is_none() { r.set_header(Some(&look::label(&t("Categories"), "side-title"))) });
    side.append(&gtk::ScrolledWindow::builder().child(&rows).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build());
    side.add_css_class("sidebar-pane");
    let w = count.downgrade();
    shop.watch(&count, move |s| if let Some(c) = w.upgrade() {
        let n = s.updates().len();
        c.set_visible(n > 0);
        c.set_label(&n.to_string());
    });

    shop.nav.set_hexpand(true);
    let content = gtk::Box::builder().css_classes(["content-pane"]).hexpand(true).overflow(gtk::Overflow::Hidden).build();
    content.append(&shop.nav);
    let both = look::row(0);
    both.append(&side);
    both.append(&content);
    let over = gtk::Overlay::builder().child(&both).build();
    over.add_overlay(&shop.confetti);
    shop.toasts.set_child(Some(&over));
    window.set_content(Some(&shop.toasts));

    let go = {
        let places = places.clone();
        move |shop: &Rc<Shop>, n: i32| {
            let Some(p) = places.borrow().get(n as usize).copied() else { return };
            shop.nav.replace(&[match p {
                Place::Discover => pages::discover(shop),
                Place::Mine => pages::mine(shop),
                Place::Kind(c) => pages::category(shop, c),
            }]);
        }
    };
    rows.connect_row_activated(glib::clone!(#[weak] shop, #[strong] go, #[weak] find, move |_, r| {
        find.set_text("");
        go(&shop, r.index());
    }));
    rows.select_row(rows.row_at_index(0).as_ref());
    go(&shop, 0);
    find.connect_search_changed(glib::clone!(#[weak] shop, #[weak] rows, #[strong] go, move |f| {
        let text = f.text().trim().to_owned();
        if text.is_empty() {
            // Emptied by hand: back to where one was. By a click in the list: that goes there itself.
            if f.has_focus() || f.focus_child().is_some() {
                go(&shop, rows.selected_row().map_or(0, |r| r.index()));
            }
        } else {
            shop.nav.replace(&[pages::search(&shop, &text)]);
        }
    }));
    find.set_key_capture_widget(Some(&window));

    shop.load(glib::clone!(#[weak] rows, #[strong] go, move |s, fresh| {
        // Only when nobody has gone further yet.
        if (fresh || s.list.borrow().apps.is_empty()) && s.nav.navigation_stack().n_items() == 1 && rows.selected_row().is_none_or(|r| r.index() == 0) {
            go(s, 0);
        }
    }));

    // Apps also come and go through the Satchels folder.
    let folder = gio::File::for_path(glib::user_data_dir().join("satchel/apps"));
    if let Ok(m) = folder.monitor_directory(gio::FileMonitorFlags::NONE, gio::Cancellable::NONE) {
        let wait: Rc<RefCell<Option<glib::SourceId>>> = Rc::default();
        m.connect_changed(glib::clone!(#[weak] shop, move |_, _, _, _| {
            if let Some(s) = wait.take() {
                s.remove();
            }
            let w = wait.clone();
            wait.replace(Some(glib::timeout_add_local_once(std::time::Duration::from_millis(400), move || {
                w.take();
                shop.look_again();
            })));
        }));
        // Watching goes on as long as this is kept.
        window.connect_destroy(move |_| { m.cancel(); });
    }
    window.present();
    shop
}

fn main() -> glib::ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--check") {
        return glib::ExitCode::from(check() as u8);
    }
    glib::set_application_name("Satchel Store");
    let app = adw::Application::new(Some(ID), gio::ApplicationFlags::HANDLES_COMMAND_LINE);
    let shop: Rc<RefCell<Option<Rc<Shop>>>> = Rc::default();
    app.connect_command_line(move |app, line| {
        let s = shop.borrow_mut().get_or_insert_with(|| build(app)).clone();
        s.window.present();
        if let Some(id) = line.arguments().get(1).and_then(|a| a.to_str()).map(|a| a.trim_start_matches("satchel:").trim_matches('/').to_owned()) {
            if s.app(&id).is_some() {
                pages::show_app(&s, &id);
            } else {
                s.load(move |s, _| pages::show_app(s, &id));
            }
        }
        glib::ExitCode::SUCCESS
    });
    app.connect_window_removed(|app, _| app.quit());
    app.run()
}
