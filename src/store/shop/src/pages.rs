//! The pages of the store.
use crate::data;
use crate::look::{self, background, column, label, row, words};
use crate::shop::Shop;
use adw::prelude::*;
use gtk::{gio, glib};
use satchel_format::CATEGORIES;
use satchel_store::{client, App, Feedback, Rating, Report, Unrate, REPORTS};
use satchel_text::{fill, t};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub fn kind(category: &str) -> (&'static str, &'static str) {
    match category {
        "social" => ("Social", "system-users-symbolic"),
        "creativity" => ("Creativity", "applications-graphics-symbolic"),
        "productivity" => ("Productivity", "x-office-document-symbolic"),
        "games" => ("Games", "applications-games-symbolic"),
        "utilities" => ("Utilities", "applications-utilities-symbolic"),
        _ => ("Development", "applications-engineering-symbolic"),
    }
}

fn number(n: f64) -> String {
    format!("{n:.1}")
}

fn date(time: u64) -> String {
    glib::DateTime::from_unix_local(time as i64).and_then(|d| d.format("%x")).map(Into::into).unwrap_or_default()
}

/// A page that scrolls, with its things in the middle.
fn page(title: &str, inside: &gtk::Box) -> adw::NavigationPage {
    inside.set_margin_top(8);
    inside.set_margin_bottom(44);
    inside.set_margin_start(26);
    inside.set_margin_end(26);
    let clamp = adw::Clamp::builder().maximum_size(1060).tightening_threshold(900).child(inside).build();
    let scroll = gtk::ScrolledWindow::builder().child(&clamp).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
    let view = adw::ToolbarView::builder().content(&scroll).build();
    view.add_top_bar(&adw::HeaderBar::builder().show_title(false).build());
    adw::NavigationPage::builder().title(title).child(&view).build()
}

fn small_stars(shop: &Rc<Shop>, a: &App) -> gtk::Box {
    let b = row(5);
    let (w, id) = (b.downgrade(), a.id.clone());
    let shown = Cell::new(None);
    shop.watch(&b, move |s| {
        let Some(b) = w.upgrade() else { return };
        let stars = s.stars_of(&id);
        if shown.replace(Some(stars)) == Some(stars) {
            return;
        }
        look::empty(&b);
        b.set_visible(stars.count() > 0);
        b.append(&look::stars(stars.average(), 11));
        b.append(&label(&stars.count().to_string(), "caption quiet"));
    });
    b
}

/// An app as a card; a click opens its page.
pub fn tile(shop: &Rc<Shop>, a: &App, place: Option<usize>) -> gtk::Widget {
    let b = row(14);
    if let Some(n) = place {
        b.append(&label(&n.to_string(), "place"));
    }
    b.append(&shop.icon(a, 60));
    let names = column(2);
    names.set_valign(gtk::Align::Center);
    names.set_hexpand(true);
    names.append(&label(&a.name, "name"));
    let about = words(&a.summary, "caption quiet");
    about.set_lines(2);
    about.set_max_width_chars(20);
    about.set_ellipsize(gtk::pango::EllipsizeMode::End);
    names.append(&about);
    names.append(&small_stars(shop, a));
    b.append(&names);
    b.append(&shop.button(a, false));
    b.add_css_class("tile");
    b.set_widget_name(&a.id);
    b.set_focusable(true);
    b.set_cursor_from_name(Some("pointer"));
    b.update_property(&[gtk::accessible::Property::Label(&a.name)]);
    b.set_accessible_role(gtk::AccessibleRole::Button);
    let (s, id) = (Rc::downgrade(shop), a.id.clone());
    let open = Rc::new(move || if let Some(s) = s.upgrade() { show_app(&s, &id) });
    let click = gtk::GestureClick::new();
    let o = open.clone();
    click.connect_released(move |g, _, x, y| if g.widget().is_some_and(|w| w.contains(x, y)) { o() });
    b.add_controller(click);
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(move |k, key, _, _| {
        // Enter on the button inside is for the button.
        if matches!(key, gtk::gdk::Key::Return | gtk::gdk::Key::space) && k.widget().is_some_and(|w| w.has_focus()) {
            open();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    b.add_controller(keys);
    b.upcast()
}

fn grid(shop: &Rc<Shop>, apps: &[App], numbers: bool) -> gtk::FlowBox {
    let f = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).homogeneous(true).min_children_per_line(1).max_children_per_line(3).column_spacing(6).row_spacing(6).build();
    for (n, a) in apps.iter().enumerate() {
        let w = tile(shop, a, numbers.then_some(n + 1));
        w.set_width_request(290);
        let c = gtk::FlowBoxChild::builder().child(&w).focusable(false).build();
        f.append(&c);
    }
    f
}

fn shelf(title: &str, text: &str) -> gtk::Box {
    let b = column(2);
    b.append(&label(title, "shelf-title"));
    if !text.is_empty() {
        b.append(&words(text, "quiet"));
    }
    b.set_margin_top(18);
    b.set_margin_bottom(4);
    b.set_margin_start(4);
    b
}

/// The front page's own colours for a banner.
fn paint(w: &gtk::Box, colors: &[String; 2]) {
    let class = format!("paint-{}-{}", &colors[0][1..], &colors[1][1..]);
    let p = gtk::CssProvider::new();
    p.load_from_string(&format!(".{class} {{ background: radial-gradient(circle at 82% 8%, rgb(255 255 255 / 26%), transparent 42%), linear-gradient(125deg, {}, {}); }}", colors[0], colors[1]));
    gtk::style_context_add_provider_for_display(&w.display(), &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    w.add_css_class(&class);
}

fn banners(shop: &Rc<Shop>) -> Option<gtk::Box> {
    let list = shop.list.borrow().clone();
    let all: Vec<_> = list.front.banners.iter().filter_map(|b| Some((b, list.app(&b.app)?))).collect();
    if all.is_empty() {
        return None;
    }
    let c = adw::Carousel::builder().spacing(16).allow_scroll_wheel(false).build();
    for (b, a) in &all {
        let text = column(8);
        text.set_valign(gtk::Align::Center);
        text.set_hexpand(true);
        if !b.over.is_empty() {
            text.append(&label(&t(&b.over).to_uppercase(), "over"));
        }
        text.append(&words(&b.title, "title"));
        text.append(&words(&b.text, "text"));
        let get = shop.button(a, true);
        get.set_halign(gtk::Align::Start);
        get.set_margin_top(10);
        text.append(&get);
        let w = row(24);
        w.append(&text);
        let icon = shop.icon(a, 168);
        icon.add_css_class("float");
        icon.set_margin_end(20);
        w.append(&icon);
        for (m, n) in [(gtk::Widget::set_margin_top as fn(&gtk::Widget, i32), 30), (gtk::Widget::set_margin_bottom, 30), (gtk::Widget::set_margin_start, 36), (gtk::Widget::set_margin_end, 26)] {
            m(w.upcast_ref(), n);
        }
        let frame = column(0);
        frame.append(&w);
        frame.add_css_class("banner");
        frame.set_hexpand(true);
        frame.set_cursor_from_name(Some("pointer"));
        paint(&frame, &b.colors);
        let click = gtk::GestureClick::new();
        let (s, id) = (Rc::downgrade(shop), a.id.clone());
        click.connect_released(move |_, _, _, _| if let Some(s) = s.upgrade() { show_app(&s, &id) });
        frame.add_controller(click);
        c.append(&frame);
    }
    let b = column(6);
    b.append(&c);
    if all.len() > 1 {
        b.append(&adw::CarouselIndicatorDots::builder().carousel(&c).build());
        // On to the next one now and then, but never while somebody is reading.
        let over = Rc::new(Cell::new(false));
        let m = gtk::EventControllerMotion::new();
        m.connect_enter(glib::clone!(#[strong] over, move |_, _, _| over.set(true)));
        m.connect_leave(glib::clone!(#[strong] over, move |_| over.set(false)));
        c.add_controller(m);
        let w = c.downgrade();
        glib::timeout_add_seconds_local(7, move || {
            let Some(c) = w.upgrade() else { return glib::ControlFlow::Break };
            let calm = gtk::Settings::default().is_some_and(|s| !s.is_gtk_enable_animations());
            if c.is_mapped() && !over.get() && !calm {
                c.scroll_to(&c.nth_page((c.position().round() as u32 + 1) % c.n_pages()), true);
            }
            glib::ControlFlow::Continue
        });
    }
    Some(b)
}

/// Runs over the cards like a wheel of fortune and stops at an app you do not have.
fn surprise(shop: &Rc<Shop>, b: &gtk::Button, over: &gtk::Box) {
    let list = shop.list.borrow().clone();
    let new: Vec<&App> = list.apps.iter().filter(|a| data::fits(a) && !shop.have.borrow().contains_key(&a.id)).collect();
    let from = if new.is_empty() { list.apps.iter().collect() } else { new };
    if from.is_empty() {
        return;
    }
    let chosen = from[(look::seed() >> 20) as usize % from.len()].id.clone();
    let mut cards = Vec::new();
    let mut todo = vec![over.clone().upcast::<gtk::Widget>()];
    while let Some(w) = todo.pop() {
        if w.has_css_class("tile") {
            cards.push(w);
            continue;
        }
        let mut c = w.last_child();
        while let Some(x) = c {
            c = x.prev_sibling();
            todo.push(x);
        }
    }
    b.set_sensitive(false);
    let (s, b) = (shop.clone(), b.clone());
    glib::spawn_future_local(async move {
        if !cards.is_empty() && gtk::Settings::default().is_some_and(|s| s.is_gtk_enable_animations()) {
            for n in 0..14u64 {
                let c = &cards[n as usize % cards.len()];
                c.add_css_class("lucky");
                glib::timeout_future(std::time::Duration::from_millis(50 + n * n)).await;
                c.remove_css_class("lucky");
            }
        }
        b.set_sensitive(true);
        show_app(&s, &chosen);
    });
}

pub fn discover(shop: &Rc<Shop>) -> adw::NavigationPage {
    let b = column(10);
    let list = shop.list.borrow().clone();
    let head = row(12);
    let title = label(&t("Discover"), "big-title");
    title.set_hexpand(true);
    head.append(&title);
    if list.apps.len() > 1 {
        let inside = row(8);
        inside.append(&gtk::Image::from_icon_name("media-playlist-shuffle-symbolic"));
        inside.append(&gtk::Label::new(Some(&t("Surprise Me"))));
        let lucky = gtk::Button::builder().child(&inside).css_classes(["surprise"]).valign(gtk::Align::Center).build();
        lucky.connect_clicked(glib::clone!(#[weak] shop, #[weak] b, move |l| surprise(&shop, l, &b)));
        head.append(&lucky);
    }
    b.append(&head);
    if list.apps.is_empty() {
        let (icon, title, text) = if shop.offline.get() { ("network-offline-symbolic", "The Satchel Store cannot be reached.", "Check the internet connection and try again.") } else { ("satchel-app", "Opening the store…", "") };
        let s = adw::StatusPage::builder().icon_name(icon).title(t(title)).description(t(text)).vexpand(true).build();
        if shop.offline.get() {
            let again = gtk::Button::builder().label(t("Try Again")).css_classes(["pill"]).halign(gtk::Align::Center).build();
            again.connect_clicked(glib::clone!(#[weak] shop, move |_| {
                shop.offline.set(false);
                shop.nav.replace(&[discover(&shop)]);
                shop.load(|s, _| s.nav.replace(&[discover(s)]));
            }));
            s.set_child(Some(&again));
        }
        b.append(&s);
        return page(&t("Discover"), &b);
    }
    if let Some(c) = banners(shop) {
        b.append(&c);
    }
    let pick = |ids: &[String]| ids.iter().filter_map(|i| list.app(i).cloned()).collect::<Vec<_>>();
    for s in &list.front.shelves {
        let apps = pick(&s.apps);
        if !apps.is_empty() {
            // Words written for this week are in English only; two languages side by side look broken.
            let text = if satchel_text::knows(&s.text) || !satchel_text::knows(&s.title) { t(&s.text) } else { String::new() };
            b.append(&shelf(&t(&s.title), &text));
            b.append(&grid(shop, &apps, false));
        }
    }

    b.append(&shelf(&t("Categories"), ""));
    let kinds = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).homogeneous(true).min_children_per_line(2).max_children_per_line(3).column_spacing(6).row_spacing(6).build();
    for (c, _) in CATEGORIES {
        let (name, icon) = kind(c);
        let inside = row(12);
        inside.append(&gtk::Image::builder().icon_name(icon).pixel_size(24).build());
        inside.append(&gtk::Label::new(Some(&t(name))));
        let k = gtk::Button::builder().child(&inside).css_classes(["kind", *c]).build();
        k.connect_clicked(glib::clone!(#[weak] shop, move |_| shop.nav.push(&category(&shop, c))));
        kinds.append(&gtk::FlowBoxChild::builder().child(&k).focusable(false).build());
    }
    b.append(&kinds);

    // The best ones, once people have voted.
    let best = column(6);
    let (w, shown) = (best.downgrade(), RefCell::new(Vec::new()));
    shop.watch(&best, move |s| {
        let Some(best) = w.upgrade() else { return };
        let mut apps: Vec<App> = s.list.borrow().apps.iter().filter(|a| s.stars_of(&a.id).count() > 0).cloned().collect();
        apps.sort_by(|a, b| s.stars_of(&b.id).rank().total_cmp(&s.stars_of(&a.id).rank()));
        apps.truncate(6);
        let ids: Vec<String> = apps.iter().map(|a| a.id.clone()).collect();
        if shown.replace(ids.clone()) == ids {
            return;
        }
        look::empty(&best);
        if !apps.is_empty() {
            best.append(&shelf(&t("People Love These"), ""));
            best.append(&grid(s, &apps, true));
        }
    });
    b.append(&best);

    let mut new = list.apps.clone();
    new.sort_by_key(|a| std::cmp::Reverse(a.updated));
    new.truncate(9);
    b.append(&shelf(&t("New and Updated"), ""));
    b.append(&grid(shop, &new, false));

    if let Some(d) = list.developers.get(&list.front.developer) {
        b.append(&shelf(&t("Meet the Developer"), ""));
        b.append(&developer_card(shop, &list.front.developer, d));
    }
    page(&t("Discover"), &b)
}

fn monogram(name: &str, size: i32) -> gtk::Label {
    gtk::Label::builder().label(name.chars().next().unwrap_or('?').to_uppercase().to_string()).css_classes(["monogram", if size > 60 { "title-1" } else { "title-3" }]).width_request(size).height_request(size).valign(gtk::Align::Center).halign(gtk::Align::Center).build()
}

fn developer_card(shop: &Rc<Shop>, key: &str, d: &satchel_store::Developer) -> gtk::Widget {
    let b = row(18);
    b.append(&monogram(&d.name, 64));
    let names = column(3);
    names.set_hexpand(true);
    names.set_valign(gtk::Align::Center);
    names.append(&label(&d.name, "title-3"));
    if !d.about.is_empty() {
        names.append(&words(&d.about, "quiet"));
    }
    b.append(&names);
    let more = gtk::Button::builder().label(t("See Apps")).css_classes(["get"]).valign(gtk::Align::Center).build();
    let key = key.to_owned();
    more.connect_clicked(glib::clone!(#[weak] shop, move |_| shop.nav.push(&developer(&shop, &key))));
    b.append(&more);
    b.add_css_class("panel");
    b.upcast()
}

pub fn category(shop: &Rc<Shop>, id: &str) -> adw::NavigationPage {
    let b = column(12);
    let name = t(kind(id).0);
    b.append(&label(&name, "big-title"));
    let mut apps: Vec<App> = shop.list.borrow().apps.iter().filter(|a| a.category == id).cloned().collect();
    apps.sort_by(|a, b| shop.stars_of(&b.id).rank().total_cmp(&shop.stars_of(&a.id).rank()).then_with(|| a.name.cmp(&b.name)));
    if apps.is_empty() {
        b.append(&adw::StatusPage::builder().icon_name(kind(id).1).title(t("Nothing here yet")).description(t("Maybe you make the first one? Atelier helps you.")).vexpand(true).build());
    } else {
        b.append(&grid(shop, &apps, false));
    }
    page(&name, &b)
}

pub fn developer(shop: &Rc<Shop>, key: &str) -> adw::NavigationPage {
    let d = shop.developer(key);
    let b = column(12);
    let head = row(20);
    head.append(&monogram(&d.name, 92));
    let names = column(4);
    names.set_valign(gtk::Align::Center);
    names.set_hexpand(true);
    let first = row(8);
    first.append(&label(&d.name, "big-title"));
    if d.known {
        first.append(&gtk::Image::builder().icon_name("object-select-symbolic").tooltip_text(t("MAN Corporation knows this developer.")).css_classes(["accent"]).build());
    }
    names.append(&first);
    if !d.about.is_empty() {
        names.append(&words(&d.about, "quiet"));
    }
    if !d.website.is_empty() {
        names.append(&link(shop, &t("Website"), &d.website));
    }
    head.append(&names);
    b.append(&head);
    let apps: Vec<App> = shop.list.borrow().apps.iter().filter(|a| a.developer == key).cloned().collect();
    b.append(&shelf(&t("Apps"), ""));
    b.append(&grid(shop, &apps, false));
    page(&d.name, &b)
}

fn link(shop: &Rc<Shop>, text: &str, url: &str) -> gtk::Button {
    let b = gtk::Button::builder().label(text).tooltip_text(url).css_classes(["link"]).halign(gtk::Align::Start).build();
    let url = url.to_owned();
    b.connect_clicked(glib::clone!(#[weak] shop, move |_| gtk::UriLauncher::new(&url).launch(Some(&shop.window), gio::Cancellable::NONE, |_| {})));
    b
}

pub fn search(shop: &Rc<Shop>, text: &str) -> adw::NavigationPage {
    let b = column(12);
    let found: Vec<App> = shop.list.borrow().search(text).into_iter().cloned().collect();
    b.append(&label(&fill("Results for “{t}”", &[("t", text)]), "big-title"));
    if found.is_empty() {
        b.append(&adw::StatusPage::builder().icon_name("system-search-symbolic").title(t("Nothing found")).description(t("Try another word.")).vexpand(true).build());
    } else {
        b.append(&grid(shop, &found, false));
    }
    page(&t("Search"), &b)
}

/// The apps on this computer and what is newer in the store.
pub fn mine(shop: &Rc<Shop>) -> adw::NavigationPage {
    let b = column(12);
    let head = row(12);
    let title = label(&t("My Apps"), "big-title");
    title.set_hexpand(true);
    head.append(&title);
    let all = gtk::Button::builder().label(t("Update All")).css_classes(["get", "large", "first"]).valign(gtk::Align::Center).build();
    all.connect_clicked(glib::clone!(#[weak] shop, move |_| shop.updates().iter().filter(|a| !shop.busy.borrow().contains_key(&a.id)).for_each(|a| shop.get(a))));
    head.append(&all);
    b.append(&head);
    let g = adw::PreferencesGroup::new();
    let auto = adw::SwitchRow::builder().title(t("Update Apps by Themselves")).subtitle(t("New versions were looked at by MAN Corporation too.")).active(!data::notes().by_hand).build();
    auto.connect_active_notify(|a| { let on = a.is_active(); data::change_notes(|n| n.by_hand = !on) });
    g.add(&auto);
    b.append(&g);
    let rows = column(12);
    b.append(&rows);
    let (w, shown) = (rows.downgrade(), RefCell::new(None));
    shop.watch(&rows, move |s| {
        let Some(rows) = w.upgrade() else { return };
        let updates = s.updates();
        all.set_visible(!updates.is_empty());
        let list = s.list.borrow().clone();
        let state: Vec<(String, String, bool)> = s.have.borrow().values().map(|i| (i.id.clone(), i.manifest.version.clone(), updates.iter().any(|a| a.id == i.id))).collect();
        if shown.replace(Some((state.clone(), list.serial))) == Some((state, list.serial)) {
            return;
        }
        look::empty(&rows);
        let have = s.have.borrow().clone();
        for (id, why) in list.withdrawn.iter().filter(|(id, _)| have.contains_key(*id)) {
            rows.append(&withdrawn(s, id, &have[id].manifest.name, why));
        }
        if have.is_empty() {
            rows.append(&adw::StatusPage::builder().icon_name("folder-download-symbolic").title(t("No apps yet")).description(t("What you get from the store is here.")).vexpand(true).build());
        }
        let (new, rest): (Vec<_>, Vec<_>) = have.values().partition(|i| list.app(&i.id).is_some_and(|a| data::has_update(a, i)));
        for (title, some) in [("Updates", new), ("Installed", rest)] {
            if some.is_empty() {
                continue;
            }
            rows.append(&shelf(&t(title), ""));
            let g = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
            for i in some {
                g.append(&mine_row(s, i, list.app(&i.id)));
            }
            rows.append(&g);
        }
    });
    page(&t("My Apps"), &b)
}

fn mine_row(shop: &Rc<Shop>, i: &data::Installed, a: Option<&App>) -> adw::ActionRow {
    let update = a.filter(|a| data::has_update(a, i));
    let about = match update {
        Some(a) if !a.news.is_empty() => format!("{} · {}", fill("Version {v}", &[("v", version(a))]), a.news),
        Some(a) => fill("Version {v}", &[("v", version(a))]),
        None => fill("Version {v}", &[("v", &i.manifest.version)]),
    };
    let r = adw::ActionRow::builder().title(glib::markup_escape_text(&i.manifest.name)).subtitle(glib::markup_escape_text(&about)).subtitle_lines(3).build();
    let icon = match &i.icon { Some(p) => gtk::Image::from_file(p), None => gtk::Image::from_icon_name("satchel-app") };
    icon.set_pixel_size(44);
    icon.set_margin_top(6);
    icon.set_margin_bottom(6);
    r.add_prefix(&icon);
    let bin = gtk::Button::builder().icon_name("user-trash-symbolic").tooltip_text(t("Move to Trash")).css_classes(["flat", "circular"]).valign(gtk::Align::Center).build();
    let (id, name) = (i.id.clone(), i.manifest.name.clone());
    bin.connect_clicked(glib::clone!(#[weak] shop, move |_| ask_remove(&shop, &id, &name)));
    r.add_suffix(&bin);
    match a {
        Some(a) => {
            r.add_suffix(&shop.button(a, false));
            let id = a.id.clone();
            r.set_activatable(true);
            r.connect_activated(glib::clone!(#[weak] shop, move |_| show_app(&shop, &id)));
        }
        None => {
            let open = gtk::Button::builder().label(t("Open")).css_classes(["get"]).valign(gtk::Align::Center).build();
            let id = i.id.clone();
            open.connect_clicked(move |_| crate::look::open(&id));
            r.add_suffix(&open);
        }
    }
    r
}

fn withdrawn(shop: &Rc<Shop>, id: &str, name: &str, why: &str) -> gtk::Box {
    let b = row(14);
    b.add_css_class("panel");
    b.add_css_class("warn");
    b.append(&gtk::Image::builder().icon_name("dialog-warning-symbolic").pixel_size(28).build());
    let text = column(4);
    text.set_hexpand(true);
    text.append(&words(&fill("{n} was taken out of the store. Better remove it.", &[("n", name)]), "heading"));
    text.append(&words(why, "quiet"));
    b.append(&text);
    let go = gtk::Button::builder().label(t("Move to Trash")).css_classes(["pill", "destructive-action"]).valign(gtk::Align::Center).build();
    let (id, name) = (id.to_owned(), name.to_owned());
    go.connect_clicked(glib::clone!(#[weak] shop, move |_| ask_remove(&shop, &id, &name)));
    b.append(&go);
    b
}

fn ask_remove(shop: &Rc<Shop>, id: &str, name: &str) {
    let d = adw::AlertDialog::builder().heading(fill("Remove {n}?", &[("n", name)])).body(t("It goes to the Trash. Its data is kept in case you get it again.")).build();
    d.add_responses(&[("no", &t("Cancel")), ("yes", &t("Move to Trash"))]);
    d.set_response_appearance("yes", adw::ResponseAppearance::Destructive);
    let id = id.to_owned();
    d.connect_response(Some("yes"), glib::clone!(#[weak] shop, move |_, _| shop.remove(&id)));
    d.present(Some(&shop.window));
}

pub fn show_app(shop: &Rc<Shop>, id: &str) {
    if shop.nav.visible_page().and_then(|p| p.tag()).is_some_and(|t| t == *id) {
        return;
    }
    if let Some(a) = shop.app(id) {
        if shop.nav.find_page(id).is_some() {
            shop.nav.pop_to_tag(id);
            return;
        }
        shop.nav.push(&app(shop, &a));
    }
}

/// The version for this computer, or the newest one if there is none for it.
fn version(a: &App) -> &str {
    a.here().map_or(&a.version, |b| &b.version)
}

fn fact(over: &str, big: &str, under: &str) -> gtk::Box {
    let b = column(2);
    b.set_hexpand(true);
    for (text, class) in [(over, "caption quiet"), (big, "title-4"), (under, "caption quiet")] {
        let l = label(text, class);
        l.set_xalign(0.5);
        b.append(&l);
    }
    b
}

pub fn app(shop: &Rc<Shop>, a: &App) -> adw::NavigationPage {
    let b = column(18);
    let d = shop.developer(&a.developer);

    let head = row(24);
    head.append(&shop.icon(a, 128));
    let names = column(4);
    names.set_valign(gtk::Align::Center);
    names.set_hexpand(true);
    names.append(&words(&a.name, "big-title"));
    names.append(&words(&a.summary, "quiet"));
    let by = gtk::Button::builder().label(&d.name).css_classes(["link", "plain-link"]).halign(gtk::Align::Start).build();
    let key = a.developer.clone();
    by.connect_clicked(glib::clone!(#[weak] shop, move |_| shop.nav.push(&developer(&shop, &key))));
    names.append(&by);
    head.append(&names);
    head.append(&shop.button(a, true));
    b.append(&head);

    let facts = row(10);
    facts.add_css_class("panel");
    let stars = column(0);
    stars.set_hexpand(true);
    let (w, id) = (stars.downgrade(), a.id.clone());
    shop.watch(&stars, move |s| if let Some(b) = w.upgrade() {
        let n = s.stars_of(&id);
        look::empty(&b);
        let (big, under) = if n.count() == 0 { ("–".into(), t("No stars yet")) } else { (number(n.average()), fill("{n} ratings", &[("n", &n.count().to_string())])) };
        b.append(&fact(&t("Stars"), &big, &under));
    });
    facts.append(&stars);
    facts.append(&fact(&t("Category"), &t(kind(&a.category).0), ""));
    facts.append(&fact(&t("Version"), version(a), &date(a.updated)));
    if let Some(b) = a.here().or_else(|| a.builds.values().next()) {
        facts.append(&fact(&t("Size"), &glib::format_size(b.app.size), &satchel_store::processor_names(a.builds.keys().map(String::as_str))));
    }
    b.append(&facts);

    if !a.shots.is_empty() {
        let shots = row(14);
        for p in &a.shots {
            let height = 330;
            let width = if p.height > 0 { (p.width as i32 * height / p.height as i32).clamp(160, 760) } else { 528 };
            let v = gtk::Picture::builder().content_fit(gtk::ContentFit::Cover).width_request(width).height_request(height).css_classes(["shot"]).overflow(gtk::Overflow::Hidden).cursor(&gtk::gdk::Cursor::from_name("zoom-in", None).unwrap()).alternative_text(fill("A picture of {n}", &[("n", &a.name)])).build();
            let w = v.downgrade();
            shop.picture(p, move |t| if let Some(v) = w.upgrade() { v.set_paintable(Some(&t)) });
            let click = gtk::GestureClick::new();
            click.connect_released(glib::clone!(#[weak] shop, #[weak] v, move |_, _, _, _| if let Some(p) = v.paintable() { large(&shop, &p) }));
            v.add_controller(click);
            shots.append(&v);
        }
        let sideways = gtk::ScrolledWindow::builder().child(&shots).vscrollbar_policy(gtk::PolicyType::Never).overflow(gtk::Overflow::Hidden).css_classes(["shot"]).build();
        // GTK would keep the wheel for itself here, and the page would not go on.
        let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
        wheel.set_propagation_phase(gtk::PropagationPhase::Capture);
        wheel.connect_scroll(|c, x, y| {
            let page = c.widget().and_then(|w| w.parent()).and_then(|p| p.ancestor(gtk::ScrolledWindow::static_type())).and_downcast::<gtk::ScrolledWindow>();
            let shift = c.current_event_state().contains(gtk::gdk::ModifierType::SHIFT_MASK);
            let Some(page) = page.filter(|_| y.abs() > x.abs() && !shift) else { return glib::Propagation::Proceed };
            let a = page.vadjustment();
            let step = if c.unit() == gtk::gdk::ScrollUnit::Wheel { a.page_size().powf(2.0 / 3.0) } else { 1.0 };
            a.set_value(a.value() + y * step);
            glib::Propagation::Stop
        });
        sideways.add_controller(wheel);
        b.append(&sideways);
    }

    let about = words(&a.description, "body");
    about.set_selectable(true);
    b.append(&about);
    if !a.news.is_empty() {
        b.append(&shelf(&t("What’s New"), ""));
        b.append(&words(&a.news, "body"));
    }

    let safe = adw::PreferencesGroup::builder().title(t("What It May Ask For")).description(t("It runs in a sandbox and cannot see your files. MAN asks you the first time it wants one of these.")).build();
    let p = &a.permissions;
    let hosts = |i: &satchel_format::Internet| if i.hosts.is_empty() { i.reason.clone() } else { format!("{} ({})", i.reason, i.hosts.join(", ")) };
    let asks = [("Internet", "network-wireless-symbolic", p.internet.as_ref().map(hosts)), ("Notifications", "preferences-system-notifications-symbolic", p.notifications.as_ref().map(|r| r.reason.clone())), ("Microphone", "audio-input-microphone-symbolic", p.microphone.as_ref().map(|r| r.reason.clone())), ("Camera", "camera-photo-symbolic", p.camera.as_ref().map(|r| r.reason.clone())), ("Keyboard Shortcuts", "input-keyboard-symbolic", p.shortcuts.as_ref().map(|r| r.reason.clone())), ("Making Apps", "applications-engineering-symbolic", p.developer.as_ref().map(|r| r.reason.clone()))];
    let mut some = false;
    for (name, icon, why) in asks {
        let Some(why) = why else { continue };
        some = true;
        let r = adw::ActionRow::builder().title(t(name)).subtitle(glib::markup_escape_text(&why)).build();
        r.add_prefix(&gtk::Image::from_icon_name(icon));
        safe.add(&r);
    }
    if !some {
        let r = adw::ActionRow::builder().title(t("It asks for nothing.")).build();
        r.add_prefix(&gtk::Image::from_icon_name("security-high-symbolic"));
        safe.add(&r);
    }
    b.append(&safe);
    b.append(&opinions(shop, a));

    let more: Vec<App> = shop.list.borrow().apps.iter().filter(|o| o.developer == a.developer && o.id != a.id).take(3).cloned().collect();
    if !more.is_empty() {
        b.append(&shelf(&fill("More by {d}", &[("d", &d.name)]), ""));
        b.append(&grid(shop, &more, false));
    }
    let last = row(6);
    last.set_halign(gtk::Align::Center);
    if !a.website.is_empty() {
        last.append(&link(shop, &t("Website"), &a.website));
    }
    let wrong = gtk::Button::builder().label(t("Report a Problem")).css_classes(["link"]).build();
    let app = a.clone();
    wrong.connect_clicked(glib::clone!(#[weak] shop, move |_| report(&shop, &app)));
    last.append(&wrong);
    b.append(&last);
    let p = page(&a.name, &b);
    p.set_tag(Some(&a.id));
    p
}

/// A picture as big as the window.
fn large(shop: &Rc<Shop>, p: &gtk::gdk::Paintable) {
    let v = gtk::Picture::builder().paintable(p).content_fit(gtk::ContentFit::Contain).margin_top(12).margin_bottom(12).margin_start(12).margin_end(12).build();
    let bar = adw::HeaderBar::builder().show_title(false).build();
    let t = adw::ToolbarView::builder().content(&v).build();
    t.add_top_bar(&bar);
    let (w, h) = (shop.window.width() - 60, shop.window.height() - 60);
    adw::Dialog::builder().child(&t).content_width(w).content_height(h).build().present(Some(&shop.window));
}

/// Stars and what people wrote.
fn opinions(shop: &Rc<Shop>, a: &App) -> gtk::Box {
    let b = column(14);
    let head = row(12);
    let title = shelf(&t("Stars and Feedback"), "");
    title.set_hexpand(true);
    head.append(&title);
    let write = gtk::Button::builder().css_classes(["get"]).valign(gtk::Align::End).margin_bottom(6).build();
    head.append(&write);
    b.append(&head);
    let app = a.clone();
    write.connect_clicked(glib::clone!(#[weak] shop, move |_| rate(&shop, &app)));

    let sum = row(28);
    sum.add_css_class("panel");
    b.append(&sum);
    let (w, id) = (sum.downgrade(), a.id.clone());
    shop.watch(&sum, move |s| {
        let Some(sum) = w.upgrade() else { return };
        // Only who has the app can say how it is.
        write.set_visible(s.have.borrow().contains_key(&id));
        write.set_label(&t(if data::notes().said.contains_key(&id) { "Change My Stars" } else { "Give Stars" }));
        let n = s.stars_of(&id);
        look::empty(&sum);
        if n.count() == 0 {
            sum.append(&words(&t("Nobody has given stars yet. Get the app and be the first!"), "quiet"));
            return;
        }
        let left = column(4);
        left.set_valign(gtk::Align::Center);
        let big = label(&number(n.average()), "average");
        big.set_xalign(0.5);
        left.append(&big);
        left.append(&look::stars(n.average(), 16));
        sum.append(&left);
        let bars = column(6);
        bars.set_hexpand(true);
        bars.set_valign(gtk::Align::Center);
        for s in (1..=5usize).rev() {
            let r = row(10);
            r.append(&label(&s.to_string(), "caption quiet"));
            r.append(&gtk::ProgressBar::builder().fraction(n.0[s - 1] as f64 / n.count() as f64).hexpand(true).valign(gtk::Align::Center).css_classes(["bars"]).build());
            bars.append(&r);
        }
        sum.append(&bars);
    });

    let said = column(10);
    b.append(&said);
    let (id, w) = (a.id.clone(), said.downgrade());
    background(move || client::feedback(&id), move |r| if let (Some(said), Ok(all)) = (w.upgrade(), r) {
        // The rest opens when somebody wants it.
        let mut rest = all.into_iter();
        for f in rest.by_ref().take(5) {
            said.append(&one(&f));
        }
        let rest: Vec<Feedback> = rest.collect();
        if !rest.is_empty() {
            let more = gtk::Button::builder().label(t("Show More")).css_classes(["get"]).halign(gtk::Align::Center).build();
            more.connect_clicked(glib::clone!(#[weak] said, move |m| {
                said.remove(m);
                rest.iter().for_each(|f| said.append(&one(f)));
            }));
            said.append(&more);
        }
    });
    b
}

fn one(f: &Feedback) -> gtk::Box {
    let b = column(6);
    b.add_css_class("panel");
    let top = row(8);
    top.append(&look::stars(f.stars as f64, 13));
    let name = label(&if f.name.is_empty() { t("Somebody") } else { f.name.clone() }, "heading");
    name.set_hexpand(true);
    top.append(&name);
    top.append(&label(&date(f.time), "caption quiet"));
    b.append(&top);
    b.append(&words(&f.text, "body"));
    if !f.answer.is_empty() {
        let a = column(2);
        a.add_css_class("answer");
        a.append(&label(&t("The developer answered"), "caption quiet"));
        a.append(&words(&f.answer, "body"));
        b.append(&a);
    }
    b
}

fn text_field(text: &str, hint: &str) -> (gtk::Frame, gtk::TextView) {
    let v = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).left_margin(12).right_margin(12).top_margin(10).bottom_margin(10).accepts_tab(false).build();
    v.buffer().set_text(text);
    v.update_property(&[gtk::accessible::Property::Label(hint)]);
    let h = words(hint, "quiet");
    h.set_can_target(false);
    h.set_valign(gtk::Align::Start);
    h.set_margin_start(12);
    h.set_margin_top(10);
    h.set_margin_end(12);
    h.set_visible(text.is_empty());
    v.buffer().connect_changed(glib::clone!(#[weak] h, move |b| h.set_visible(b.char_count() == 0)));
    let o = gtk::Overlay::builder().child(&gtk::ScrolledWindow::builder().child(&v).min_content_height(110).build()).build();
    o.add_overlay(&h);
    (gtk::Frame::builder().child(&o).css_classes(["card"]).overflow(gtk::Overflow::Hidden).build(), v)
}

fn written(v: &gtk::TextView) -> String {
    let b = v.buffer();
    b.text(&b.start_iter(), &b.end_iter(), false).trim().to_owned()
}

fn rate(shop: &Rc<Shop>, a: &App) {
    let notes = data::notes();
    let before = notes.said.get(&a.id).cloned();
    let (now, text) = before.clone().unwrap_or((0, String::new()));
    let b = column(14);
    for (m, n) in [(gtk::Widget::set_margin_top as fn(&gtk::Widget, i32), 6), (gtk::Widget::set_margin_bottom, 22), (gtk::Widget::set_margin_start, 24), (gtk::Widget::set_margin_end, 24)] {
        m(b.upcast_ref(), n);
    }
    let icon = shop.icon(a, 72);
    icon.set_halign(gtk::Align::Center);
    b.append(&icon);
    let title = words(&fill("How do you like {n}?", &[("n", &a.name)]), "title-3");
    title.set_xalign(0.5);
    title.set_justify(gtk::Justification::Center);
    b.append(&title);

    let chosen = Rc::new(Cell::new(now));
    let send = gtk::Button::builder().label(t("Send")).css_classes(["pill", "suggested-action"]).sensitive(now > 0).build();
    let stars = row(2);
    stars.set_halign(gtk::Align::Center);
    let images: Rc<Vec<gtk::Image>> = Rc::new((0..5).map(|_| gtk::Image::builder().pixel_size(34).build()).collect());
    let paint = { let i = images.clone(); move |n: u8| i.iter().enumerate().for_each(|(k, i)| i.set_icon_name(Some(if (k as u8) < n { "starred-symbolic" } else { "non-starred-symbolic" }))) };
    paint(now);
    for (n, i) in images.iter().enumerate() {
        let s = gtk::Button::builder().child(i).css_classes(["star"]).tooltip_text(fill("{n} of 5", &[("n", &(n + 1).to_string())])).build();
        s.connect_clicked(glib::clone!(#[strong] chosen, #[strong] paint, #[weak] send, move |_| {
            chosen.set(n as u8 + 1);
            paint(n as u8 + 1);
            send.set_sensitive(true);
        }));
        stars.append(&s);
    }
    b.append(&stars);
    let (frame, field) = text_field(&text, &t("What is good, what could be better? (You can leave this empty.)"));
    b.append(&frame);
    let name = gtk::Entry::builder().placeholder_text(t("Your name, if you like")).text(&notes.name).max_length(40).build();
    b.append(&name);
    let note = words(&t("Stars count right away. Everybody can see your words once MAN Corporation has read them."), "caption quiet");
    b.append(&note);
    let buttons = row(10);
    buttons.set_homogeneous(true);
    let gone = gtk::Button::builder().label(t("Take Back")).css_classes(["pill"]).visible(before.is_some()).build();
    buttons.append(&gone);
    buttons.append(&send);
    b.append(&buttons);

    let bar = adw::ToolbarView::builder().content(&b).build();
    bar.add_top_bar(&adw::HeaderBar::builder().show_title(false).build());
    let d = adw::Dialog::builder().title(t("Give Stars")).child(&bar).content_width(440).build();
    let done = |shop: &Rc<Shop>, d: &adw::Dialog, r: satchel_format::Result<()>, thanks: &str| match r {
        Ok(()) => {
            d.close();
            shop.say(&t(thanks));
            shop.load_stars();
        }
        Err(p) => {
            d.set_sensitive(true);
            shop.problem(&p);
        }
    };
    let app = a.clone();
    let version = shop.have.borrow().get(&a.id).map_or(version(a).to_owned(), |i| i.manifest.version.clone());
    send.connect_clicked(glib::clone!(#[weak] shop, #[weak] d, move |_| {
        let r = Rating { app: app.id.clone(), version: version.clone(), stars: chosen.get(), name: name.text().trim().to_owned(), text: written(&field), time: satchel_store::now() };
        d.set_sensitive(false);
        background(move || { client::send(&r, &data::voice()?)?; data::change_notes(|n| { n.name = r.name.clone(); n.said.insert(r.app, (r.stars, r.text)); }); Ok(()) }, move |r| done(&shop, &d, r, "Thank you!"));
    }));
    let id = a.id.clone();
    gone.connect_clicked(glib::clone!(#[weak] shop, #[weak] d, move |_| {
        let m = Unrate { app: id.clone(), time: satchel_store::now() };
        d.set_sensitive(false);
        background(move || { client::send(&m, &data::voice()?)?; data::change_notes(|n| drop(n.said.remove(&m.app))); Ok(()) }, move |r| done(&shop, &d, r, "Your stars were taken back."));
    }));
    d.present(Some(&shop.window));
}

fn report(shop: &Rc<Shop>, a: &App) {
    let b = column(12);
    let d = adw::AlertDialog::builder().heading(fill("What is wrong with {n}?", &[("n", &a.name)])).extra_child(&b).build();
    let names = ["It does harm", "It does not work", "It is a copy of another app", "It is offensive", "Something else"];
    let g = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
    let chosen = Rc::new(Cell::new(0));
    let mut first: Option<gtk::CheckButton> = None;
    for (n, name) in names.iter().enumerate() {
        let c = gtk::CheckButton::builder().active(n == 0).valign(gtk::Align::Center).build();
        c.set_group(first.as_ref());
        first.get_or_insert(c.clone());
        c.connect_toggled(glib::clone!(#[strong] chosen, move |c| if c.is_active() { chosen.set(n) }));
        let r = adw::ActionRow::builder().title(t(name)).activatable_widget(&c).build();
        r.add_prefix(&c);
        g.append(&r);
    }
    b.append(&g);
    let (frame, field) = text_field("", &t("Tell us more"));
    b.append(&frame);
    d.add_responses(&[("no", &t("Cancel")), ("yes", &t("Send"))]);
    d.set_response_appearance("yes", adw::ResponseAppearance::Suggested);
    let id = a.id.clone();
    d.connect_response(Some("yes"), glib::clone!(#[weak] shop, move |_, _| {
        let r = Report { app: id.clone(), why: REPORTS[chosen.get()].into(), text: written(&field), time: satchel_store::now() };
        background(move || client::send(&r, &data::voice()?), move |r| match r {
            Ok(()) => shop.say(&t("Thank you. We will look at it.")),
            Err(p) => shop.problem(&p),
        });
    }));
    d.present(Some(&shop.window));
}
