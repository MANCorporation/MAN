//! Three pages: what waits, the apps in the store, the front page.
use crate::shelf::{Checked, Shelf};
use adw::prelude::*;
use gtk::{gdk, gio, glib};
use satchel_format::{fingerprint, Problem, Result};
use satchel_store::*;
use shop::look::{self, background, column, label, row, words};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

struct Desk {
    window: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    nav: adw::NavigationView,
    waiting: gtk::Box,
    apps: gtk::Box,
    front: gtk::Box,
    stack: adw::ViewStack,
    shelf: RefCell<Option<Arc<Shelf>>>,
    list: RefCell<Catalog>,
    busy: Cell<u32>,
    spinner: adw::Spinner,
}

const COLORS: [(&str, [&str; 2]); 6] = [("Navy", ["#22304f", "#3f6cff"]), ("Rose", ["#f0568c", "#7b3bd0"]), ("Sunset", ["#ff9640", "#e2415f"]), ("Forest", ["#1f9d6b", "#0b5f73"]), ("Violet", ["#7b61ff", "#2f2a8c"]), ("Night", ["#1b2140", "#4a5a8c"])];

fn date(t: u64) -> String {
    glib::DateTime::from_unix_local(t as i64).and_then(|d| d.format("%-d %b, %H:%M")).map(Into::into).unwrap_or_default()
}

fn button(text: &str, class: &str) -> gtk::Button {
    let b = gtk::Button::builder().label(text).valign(gtk::Align::Center).build();
    class.split(' ').filter(|c| !c.is_empty()).for_each(|c| b.add_css_class(c));
    b
}

fn scrolled(b: &gtk::Box) -> gtk::ScrolledWindow {
    b.set_margin_top(18);
    b.set_margin_bottom(40);
    b.set_margin_start(20);
    b.set_margin_end(20);
    gtk::ScrolledWindow::builder().child(&adw::Clamp::builder().maximum_size(860).child(b).build()).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build()
}

fn picture(bytes: &[u8]) -> Option<gdk::Texture> {
    gdk::Texture::from_bytes(&glib::Bytes::from(bytes)).ok()
}

impl Desk {
    fn problem(&self, p: &Problem) {
        let d = adw::AlertDialog::builder().heading("That did not work").body(format!("{}\n\n{}", p.message, p.fix)).build();
        d.add_responses(&[("ok", "OK")]);
        d.present(Some(&self.window));
    }

    fn say(&self, text: &str) {
        self.toasts.add_toast(adw::Toast::builder().title(glib::markup_escape_text(text)).timeout(5).build());
    }

    /// Something slow, with the store's folder and key.
    fn work<T: Send + 'static>(self: &Rc<Self>, f: impl FnOnce(&Shelf) -> Result<T> + Send + 'static, done: impl FnOnce(&Rc<Self>, T) + 'static) {
        let known = self.shelf.borrow().clone();
        self.busy.set(self.busy.get() + 1);
        self.spinner.set_visible(true);
        let me = self.clone();
        background(move || { let s = match known { Some(s) => s, None => Arc::new(Shelf::open()?) }; let r = f(&s); Ok((s, r)) }, move |r: Result<(Arc<Shelf>, Result<T>)>| {
            me.busy.set(me.busy.get() - 1);
            me.spinner.set_visible(me.busy.get() > 0);
            match r {
                Ok((s, r)) => {
                    me.shelf.replace(Some(s));
                    match r {
                        Ok(t) => done(&me, t),
                        Err(p) => {
                            me.window.set_sensitive(true);
                            me.problem(&p)
                        }
                    }
                }
                Err(p) => {
                    me.window.set_sensitive(true);
                    me.problem(&p)
                }
            }
        });
    }

    fn order(self: &Rc<Self>, what: What, text: &'static str) {
        self.work(move |s| client::order(what, &s.key), move |me, _| {
            me.say(text);
            me.load_waiting();
        });
    }

    fn load(self: &Rc<Self>) {
        self.work(|s| s.list(), |me, c| {
            me.list.replace(c);
            me.show_apps();
            me.show_front();
            me.load_waiting();
        });
    }

    fn load_waiting(self: &Rc<Self>) {
        self.work(|s| client::order(What::Waiting, &s.key), |me, b| match serde_json::from_slice::<Waiting>(&b) {
            Ok(w) => me.show_waiting(&w),
            Err(e) => me.problem(&Problem::new(format!("The server’s answer cannot be read: {e}"), "Update the server.")),
        });
    }

    fn name(&self, id: &str) -> String {
        self.list.borrow().app(id).map_or(id.to_owned(), |a| a.name.clone())
    }

    fn show_waiting(self: &Rc<Self>, w: &Waiting) {
        look::empty(&self.waiting);
        let n = w.apps.len() + w.feedback.len() + w.answers.len() + w.reports.len();
        if let Some(p) = self.stack.child_by_name("waiting").map(|c| self.stack.page(&c)) {
            p.set_badge_number(n as u32);
            p.set_needs_attention(n > 0);
        }
        if n == 0 {
            self.waiting.append(&adw::StatusPage::builder().icon_name("object-select-symbolic").title("All Done").description("Nothing is waiting for you.").vexpand(true).build());
            return;
        }
        let group = |title: &str, about: &str| {
            let g = adw::PreferencesGroup::builder().title(title).description(about).margin_bottom(18).build();
            self.waiting.append(&g);
            g
        };
        if !w.apps.is_empty() {
            let g = group("Apps", "Look at an app, then let it in or tell its developer what is missing.");
            for a in &w.apps {
                let new = if self.list.borrow().app(&a.id).is_some() { "Update" } else { "New" };
                let r = adw::ActionRow::builder().title(glib::markup_escape_text(&format!("{} {}", a.name, a.version))).subtitle(glib::markup_escape_text(&format!("{new} · {} · {} · {}", processor_names(a.processors.split_whitespace()), a.id, date(a.time)))).build();
                let look = button("Look at It", "suggested-action pill");
                let number = a.number;
                look.connect_clicked(glib::clone!(#[strong(rename_to = me)] self, move |b| {
                    b.set_sensitive(false);
                    let b = b.clone();
                    me.work(move |s| {
                        let p = Parcel::read(&client::order(What::Fetch { number }, &s.key)?[..])?;
                        let c = Checked::new(&p)?;
                        let scan = c.scan();
                        Ok((p, c, scan))
                    }, move |me, (p, c, scan)| {
                        b.set_sensitive(true);
                        me.nav.push(&me.look_at(number, p, c, scan));
                    });
                }));
                r.add_suffix(&look);
                g.add(&r);
            }
        }
        for (title, about, all, answer) in [("Feedback", "Everybody can read it once you allow it. The stars count already.", &w.feedback, false), ("Answers of Developers", "", &w.answers, true)] {
            if all.is_empty() {
                continue;
            }
            let g = group(title, about);
            for (app, f) in all {
                let text = if answer { format!("“{}”\n→ {}", f.text, f.answer) } else { f.text.clone() };
                let r = adw::ActionRow::builder().title(glib::markup_escape_text(&format!("{} · {} {}", self.name(app), "★".repeat(f.stars as usize), f.name))).subtitle(glib::markup_escape_text(&text)).subtitle_lines(12).build();
                let n = f.number;
                let what = move |show| if answer { What::Answer { number: n, show } } else { What::Feedback { number: n, show } };
                let (yes, no) = (button("Allow", "suggested-action"), button("Hide", ""));
                yes.connect_clicked(glib::clone!(#[strong(rename_to = me)] self, move |b| { b.set_sensitive(false); me.order(what(true), "Everybody can see it now.") }));
                no.connect_clicked(glib::clone!(#[strong(rename_to = me)] self, move |b| { b.set_sensitive(false); me.order(what(false), "It stays hidden.") }));
                r.add_suffix(&no);
                r.add_suffix(&yes);
                if !answer {
                    let block = gtk::Button::builder().icon_name("action-unavailable-symbolic").tooltip_text("Block this computer: its stars no longer count").valign(gtk::Align::Center).css_classes(["flat"]).build();
                    block.connect_clicked(glib::clone!(#[strong(rename_to = me)] self, move |b| { b.set_sensitive(false); me.order(What::Block { number: n }, "Blocked.") }));
                    r.add_suffix(&block);
                }
                g.add(&r);
            }
        }
        if !w.reports.is_empty() {
            let g = group("Reports", "Somebody says something is wrong with an app.");
            for p in &w.reports {
                let r = adw::ActionRow::builder().title(glib::markup_escape_text(&format!("{}: {}", self.name(&p.app), p.why))).subtitle(glib::markup_escape_text(&format!("{}\n{}", p.text, date(p.time)))).subtitle_lines(12).build();
                let done = button("Dealt With", "");
                let n = p.number;
                done.connect_clicked(glib::clone!(#[strong(rename_to = me)] self, move |b| { b.set_sensitive(false); me.order(What::Reported { number: n }, "Done.") }));
                r.add_suffix(&done);
                g.add(&r);
            }
        }
    }

    /// Everything about one app that waits.
    fn look_at(self: &Rc<Self>, number: i64, p: Parcel, c: Checked, scan: Option<std::result::Result<(), String>>) -> adw::NavigationPage {
        let b = column(20);
        let m = c.header.manifest.clone();
        let head = row(20);
        let icon = gtk::Image::builder().pixel_size(112).build();
        icon.set_paintable(picture(&c.icon).as_ref());
        head.append(&icon);
        let names = column(4);
        names.set_hexpand(true);
        names.set_valign(gtk::Align::Center);
        names.append(&words(&m.name, "title-1"));
        names.append(&words(&m.summary, "dim-label"));
        names.append(&words(&format!("Version {} · {} · by {}", m.version, m.category, m.developer), "dim-label"));
        head.append(&names);
        b.append(&head);

        let g = adw::PreferencesGroup::builder().title("What to Look At").build();
        let line = |bad: bool, text: &str| {
            let r = adw::ActionRow::builder().title(glib::markup_escape_text(text)).title_lines(0).build();
            r.add_prefix(&gtk::Image::builder().icon_name(if bad { "dialog-warning-symbolic" } else { "object-select-symbolic" }).css_classes([if bad { "warning" } else { "success" }]).build());
            g.add(&r);
        };
        line(false, "The signature is right and every file is as its developer packed it.");
        match &scan {
            Some(Ok(())) => line(false, "The virus scanner found nothing."),
            Some(Err(e)) => line(true, &format!("The virus scanner found something: {e}")),
            None => line(true, "There is no virus scanner on this computer (sudo apt install clamav)."),
        }
        for (bad, text) in c.notes(&p, &self.list.borrow()) {
            line(bad, &text);
        }
        b.append(&g);

        let text = |title: &str, t: &str| if !t.is_empty() {
            b.append(&label(title, "heading"));
            let w = words(t, "");
            w.set_selectable(true);
            b.append(&w);
        };
        text("Description", &p.listing.description);
        text("What’s new", &p.listing.news);
        text("Contact (only you see this)", &p.listing.contact);
        text("Developer key", &fingerprint(&p.key));
        if !p.shots.is_empty() {
            let shots = row(12);
            for s in &p.shots {
                shots.append(&gtk::Picture::builder().paintable(&picture(s).map(|t| t.upcast::<gdk::Paintable>()).unwrap_or_else(|| gdk::Paintable::new_empty(400, 260))).height_request(260).build());
            }
            b.append(&gtk::ScrolledWindow::builder().child(&shots).vscrollbar_policy(gtk::PolicyType::Never).build());
        }
        let files = adw::ExpanderRow::builder().title(format!("{} files, {}", c.header.files.len(), glib::format_size(c.header.files.iter().map(|f| f.size).sum()))).build();
        for f in c.header.files.iter().take(300) {
            files.add_row(&adw::ActionRow::builder().title(glib::markup_escape_text(&f.path)).subtitle(glib::format_size(f.size)).build());
        }
        let g = adw::PreferencesGroup::new();
        g.add(&files);
        b.append(&g);

        let (p, c) = (Arc::new(p), Rc::new(c));
        let buttons = row(10);
        buttons.set_halign(gtk::Align::End);
        let (try_it, no, yes) = (button("Try It", "pill"), button("Not Yet…", "pill"), button("Let It In", "pill suggested-action"));
        for x in [&try_it, &no, &yes] {
            buttons.append(x);
        }
        // The unpacked app lives as long as this button.
        try_it.connect_clicked(glib::clone!(#[strong(rename_to = me)] self, move |_| {
            let run = std::env::var_os("SATCHEL_RUN").unwrap_or_else(|| "satchel-run".into());
            match std::process::Command::new(run).arg("--dev").arg(&c.folder).spawn() {
                Ok(mut r) => drop(std::thread::spawn(move || r.wait())),
                Err(_) => me.problem(&Problem::new("Apps can only be tried on MAN.", "Open this program on a computer with MAN, or in a virtual machine.")),
            }
        }));
        no.connect_clicked(glib::clone!(#[strong(rename_to = me)] self, move |_| {
            let e = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).left_margin(10).right_margin(10).top_margin(8).bottom_margin(8).height_request(110).css_classes(["card"]).build();
            let d = adw::AlertDialog::builder().heading("What should change?").body("The developer reads this and can send the app again.").extra_child(&e).build();
            d.add_responses(&[("no", "Cancel"), ("yes", "Send")]);
            d.set_response_appearance("yes", adw::ResponseAppearance::Suggested);
            d.connect_response(Some("yes"), glib::clone!(#[strong] me, move |_, _| {
                let t = e.buffer();
                let why = t.text(&t.start_iter(), &t.end_iter(), false).trim().to_owned();
                me.nav.pop();
                me.order(What::Decide { number, published: false, why }, "The developer will see your message.");
            }));
            d.present(Some(&me.window));
        }));
        let name = m.name.clone();
        yes.connect_clicked(glib::clone!(#[strong(rename_to = me)] self, move |_| {
            let (p, name) = (p.clone(), name.clone());
            me.window.set_sensitive(false);
            me.work(move |s| {
                let c = s.publish(&p)?;
                // It is in the store now, whatever the server says.
                Ok((c, client::order(What::Decide { number, published: true, why: String::new() }, &s.key).err()))
            }, move |me, (c, trouble)| {
                me.window.set_sensitive(true);
                me.list.replace(c);
                me.nav.pop();
                me.show_apps();
                me.show_front();
                me.load_waiting();
                match trouble {
                    None => me.say(&format!("{name} is in the store. It takes up to five minutes until everybody sees it.")),
                    Some(p) => me.problem(&p),
                }
            });
        }));
        b.append(&buttons);
        let v = adw::ToolbarView::builder().content(&scrolled(&b)).build();
        v.add_top_bar(&adw::HeaderBar::new());
        adw::NavigationPage::builder().title(&m.name).child(&v).build()
    }

    fn save(self: &Rc<Self>, c: Catalog, what: &'static str) {
        self.work(move |s| s.save(c, what), |me, c| {
            me.list.replace(c);
            me.say("Saved. It takes up to five minutes until everybody sees it.");
            me.show_apps();
            me.show_front();
        });
    }

    fn show_apps(self: &Rc<Self>) {
        look::empty(&self.apps);
        let list = self.list.borrow().clone();
        if list.apps.is_empty() {
            self.apps.append(&adw::StatusPage::builder().icon_name("satchel-app").title("The store is empty").description("Let the first app in.").vexpand(true).build());
            return;
        }
        let g = adw::PreferencesGroup::builder().title("Apps").margin_bottom(18).build();
        for a in &list.apps {
            let r = adw::ActionRow::builder().title(glib::markup_escape_text(&a.name)).subtitle(glib::markup_escape_text(&format!("{} · {} · {}", a.version, a.id, list.developers[&a.developer].name))).build();
            let out = button("Take Out…", "");
            let (id, name) = (a.id.clone(), a.name.clone());
            out.connect_clicked(glib::clone!(#[strong(rename_to = me)] self, move |_| {
                let e = gtk::Entry::builder().placeholder_text("Why? Only for a harmful app").build();
                let d = adw::AlertDialog::builder().heading(format!("Take {name} out of the store?")).body("People who have it can go on using it. If it does harm, write why: then MAN warns everybody who has it.").extra_child(&e).build();
                d.add_responses(&[("no", "Cancel"), ("yes", "Take Out")]);
                d.set_response_appearance("yes", adw::ResponseAppearance::Destructive);
                let id = id.clone();
                d.connect_response(Some("yes"), glib::clone!(#[strong] me, move |_, _| {
                    let (id, why) = (id.clone(), e.text().trim().to_owned());
                    me.work(move |s| s.take_out(&id, Some(why.as_str()).filter(|w| !w.is_empty())), |me, c| {
                        me.list.replace(c);
                        me.show_apps();
                        me.show_front();
                    });
                }));
                d.present(Some(&me.window));
            }));
            r.add_suffix(&out);
            g.add(&r);
        }
        self.apps.append(&g);
        let g = adw::PreferencesGroup::builder().title("Developers").description("“Known” means you are sure who it is. The store shows a mark beside the name.").build();
        for (key, d) in &list.developers {
            let r = adw::ExpanderRow::builder().title(glib::markup_escape_text(&d.name)).subtitle(if d.known { "Known" } else { "" }).build();
            let about = adw::EntryRow::builder().title("About").text(&d.about).build();
            let site = adw::EntryRow::builder().title("Website, https://…").text(&d.website).build();
            let known = adw::SwitchRow::builder().title("Known").active(d.known).build();
            let save = button("Save", "suggested-action");
            save.set_halign(gtk::Align::End);
            save.set_margin_top(8);
            save.set_margin_bottom(8);
            save.set_margin_end(8);
            let key = key.clone();
            save.connect_clicked(glib::clone!(#[strong(rename_to = me)] self, #[weak] about, #[weak] site, #[weak] known, move |_| {
                let mut c = me.list.borrow().clone();
                if let Some(d) = c.developers.get_mut(&key) {
                    d.about = about.text().trim().into();
                    d.website = site.text().trim().into();
                    d.known = known.is_active();
                }
                me.save(c, "Developers");
            }));
            for w in [about.upcast_ref::<gtk::Widget>(), site.upcast_ref(), known.upcast_ref(), save.upcast_ref()] {
                r.add_row(w);
            }
            g.add(&r);
        }
        self.apps.append(&g);
    }

    /// Big pictures, shelves, the developer to meet.
    fn show_front(self: &Rc<Self>) {
        look::empty(&self.front);
        let list = self.list.borrow().clone();
        if list.apps.is_empty() {
            self.front.append(&adw::StatusPage::builder().icon_name("starred-symbolic").title("First let some apps in").vexpand(true).build());
            return;
        }
        // What is on the screen; "Save" makes the front page of it.
        let front = Rc::new(RefCell::new(list.front.clone()));
        let names: Vec<&str> = list.apps.iter().map(|a| a.name.as_str()).collect();
        let ids: Rc<Vec<String>> = Rc::new(list.apps.iter().map(|a| a.id.clone()).collect());
        let bar = row(10);
        let intro = words("What people see first in the store.", "dim-label");
        intro.set_hexpand(true);
        bar.append(&intro);
        let save = button("Save", "suggested-action pill");
        bar.append(&save);
        self.front.append(&bar);
        save.connect_clicked(glib::clone!(#[strong(rename_to = me)] self, #[strong] front, move |_| {
            let mut c = me.list.borrow().clone();
            c.front = front.borrow().clone();
            me.save(c, "Front page");
        }));
        // Redraws after something was added or removed, keeping what was typed.
        let again = { let (me, front) = (Rc::downgrade(self), front.clone()); Rc::new(move || if let Some(me) = me.upgrade() {
            let kept = me.list.borrow().clone();
            me.list.borrow_mut().front = front.borrow().clone();
            me.show_front();
            // Only the page shows it; the list itself changes when it is saved.
            me.list.replace(kept);
        }) };
        let entry = |title: &str, text: &str, set: Box<dyn Fn(String)>| {
            let e = adw::EntryRow::builder().title(title).text(text).build();
            e.connect_changed(move |e| set(e.text().trim().to_owned()));
            e
        };
        let g = adw::PreferencesGroup::builder().title("Big Pictures").description("At the top, one after the other.").margin_bottom(18).build();
        let add = button("Add", "");
        g.set_header_suffix(Some(&add));
        let first = ids[0].clone();
        add.connect_clicked(glib::clone!(#[strong] front, #[strong] again, #[strong] list, move |_| {
            let a = list.app(&first).unwrap();
            front.borrow_mut().banners.push(Banner { app: first.clone(), over: "New".into(), title: a.name.clone(), text: a.summary.clone(), colors: COLORS[0].1.map(Into::into) });
            again();
        }));
        for (n, x) in list.front.banners.iter().enumerate() {
            let r = adw::ExpanderRow::builder().title(glib::markup_escape_text(&x.title)).build();
            let app = adw::ComboRow::builder().title("App").model(&gtk::StringList::new(&names)).selected(ids.iter().position(|i| *i == x.app).unwrap_or(0) as u32).build();
            app.connect_selected_notify(glib::clone!(#[strong] front, #[strong] ids, move |c| front.borrow_mut().banners[n].app = ids[c.selected() as usize].clone()));
            r.add_row(&app);
            r.add_row(&entry("Above, like “App of the week”", &x.over, Box::new(glib::clone!(#[strong] front, move |t| front.borrow_mut().banners[n].over = t))));
            r.add_row(&entry("Title", &x.title, Box::new(glib::clone!(#[strong] front, move |t| front.borrow_mut().banners[n].title = t))));
            r.add_row(&entry("Text", &x.text, Box::new(glib::clone!(#[strong] front, move |t| front.borrow_mut().banners[n].text = t))));
            let known = COLORS.iter().position(|c| c.1[..] == x.colors[..]);
            let color = adw::ComboRow::builder().title("Colour").model(&gtk::StringList::new(&COLORS.map(|c| c.0))).selected(known.unwrap_or(0) as u32).build();
            color.connect_selected_notify(glib::clone!(#[strong] front, move |c| front.borrow_mut().banners[n].colors = COLORS[c.selected() as usize].1.map(Into::into)));
            r.add_row(&color);
            let gone = gtk::Button::builder().icon_name("user-trash-symbolic").tooltip_text("Remove").css_classes(["flat"]).valign(gtk::Align::Center).build();
            gone.connect_clicked(glib::clone!(#[strong] front, #[strong] again, move |_| { front.borrow_mut().banners.remove(n); again() }));
            r.add_suffix(&gone);
            g.add(&r);
        }
        self.front.append(&g);

        let g = adw::PreferencesGroup::builder().title("Shelves").description("Groups of apps with a title, like “For a Rainy Day”.").margin_bottom(18).build();
        let add = button("Add", "");
        g.set_header_suffix(Some(&add));
        add.connect_clicked(glib::clone!(#[strong] front, #[strong] again, move |_| { front.borrow_mut().shelves.push(Shelf_ { title: "New Shelf".into(), text: String::new(), apps: vec![] }); again() }));
        for (n, s) in list.front.shelves.iter().enumerate() {
            let r = adw::ExpanderRow::builder().title(glib::markup_escape_text(&s.title)).subtitle(format!("{} apps", s.apps.len())).build();
            r.add_row(&entry("Title", &s.title, Box::new(glib::clone!(#[strong] front, move |t| front.borrow_mut().shelves[n].title = t))));
            r.add_row(&entry("Text", &s.text, Box::new(glib::clone!(#[strong] front, move |t| front.borrow_mut().shelves[n].text = t))));
            for (id, name) in ids.iter().zip(&names) {
                let on = adw::SwitchRow::builder().title(glib::markup_escape_text(name)).active(s.apps.contains(id)).build();
                let id = id.clone();
                on.connect_active_notify(glib::clone!(#[strong] front, move |o| {
                    let apps = &mut front.borrow_mut().shelves[n].apps;
                    apps.retain(|a| *a != id);
                    if o.is_active() {
                        apps.push(id.clone());
                    }
                }));
                r.add_row(&on);
            }
            let gone = gtk::Button::builder().icon_name("user-trash-symbolic").tooltip_text("Remove").css_classes(["flat"]).valign(gtk::Align::Center).build();
            gone.connect_clicked(glib::clone!(#[strong] front, #[strong] again, move |_| { front.borrow_mut().shelves.remove(n); again() }));
            r.add_suffix(&gone);
            g.add(&r);
        }
        self.front.append(&g);

        let g = adw::PreferencesGroup::builder().title("Meet the Developer").build();
        let keys: Vec<String> = list.developers.keys().cloned().collect();
        let mut who = vec!["Nobody"];
        who.extend(list.developers.values().map(|d| d.name.as_str()));
        let c = adw::ComboRow::builder().title("Developer").model(&gtk::StringList::new(&who)).selected(keys.iter().position(|k| *k == list.front.developer).map_or(0, |n| n as u32 + 1)).build();
        c.connect_selected_notify(glib::clone!(#[strong] front, move |c| front.borrow_mut().developer = (c.selected() as usize).checked_sub(1).map(|n| keys[n].clone()).unwrap_or_default()));
        g.add(&c);
        self.front.append(&g);
    }
}

use satchel_store::Shelf as Shelf_;

pub fn run() {
    glib::set_application_name("Satchel Review");
    let app = adw::Application::new(Some("com.mancorporation.SatchelReview"), gio::ApplicationFlags::empty());
    app.connect_activate(|app| {
        if let Some(w) = app.active_window() {
            return w.present();
        }
        look::css();
        let window = adw::ApplicationWindow::builder().application(app).title("Satchel Review").default_width(980).default_height(760).build();
        let stack = adw::ViewStack::new();
        let (waiting, apps, front) = (column(6), column(6), column(6));
        stack.add_titled_with_icon(&scrolled(&waiting), Some("waiting"), "Waiting", "mail-unread-symbolic");
        stack.add_titled_with_icon(&scrolled(&apps), Some("apps"), "In the Store", "view-grid-symbolic");
        stack.add_titled_with_icon(&scrolled(&front), Some("front"), "Front Page", "starred-symbolic");
        let bar = adw::HeaderBar::builder().title_widget(&adw::ViewSwitcher::builder().stack(&stack).policy(adw::ViewSwitcherPolicy::Wide).build()).build();
        let again = gtk::Button::builder().icon_name("view-refresh-symbolic").tooltip_text("Look Again").build();
        bar.pack_start(&again);
        let spinner = adw::Spinner::builder().visible(false).build();
        bar.pack_start(&spinner);
        let view = adw::ToolbarView::builder().content(&stack).build();
        view.add_top_bar(&bar);
        let nav = adw::NavigationView::new();
        nav.push(&adw::NavigationPage::builder().title("Satchel Review").child(&view).build());
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&nav));
        window.set_content(Some(&toasts));
        let desk = Rc::new(Desk { window: window.clone(), toasts, nav, waiting, apps, front, stack, shelf: RefCell::default(), list: RefCell::default(), busy: Cell::new(0), spinner });
        again.connect_clicked(glib::clone!(#[strong] desk, move |_| desk.load()));
        desk.load();
        window.present();
    });
    app.run_with_args::<&str>(&[]);
}
