//! What the whole window shares: the list, the stars, what is installed and what is on its way.
use crate::data::{self, Installed};
use crate::look::{self, background, Confetti};
use adw::prelude::*;
use gtk::glib;
use satchel_format::Problem;
use satchel_store::{App, Catalog, Stars};
use satchel_text::{fill, t};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

type Watcher = (glib::WeakRef<gtk::Widget>, Rc<dyn Fn(&Rc<Shop>)>);

pub struct Shop {
    pub window: adw::ApplicationWindow,
    pub nav: adw::NavigationView,
    pub toasts: adw::ToastOverlay,
    pub confetti: Confetti,
    pub list: RefCell<Rc<Catalog>>,
    pub stars: RefCell<BTreeMap<String, Stars>>,
    pub have: RefCell<BTreeMap<String, Installed>>,
    pub busy: RefCell<HashMap<String, f64>>,
    /// The list was asked for and did not come.
    pub offline: Cell<bool>,
    watchers: RefCell<Vec<Watcher>>,
}

/// What a click on an app's button does.
#[derive(Clone, Copy, PartialEq)]
pub enum Now {
    Get,
    Update,
    Open,
    Busy(f64),
    /// Not made for this processor.
    Not,
}

impl Shop {
    pub fn new(window: &adw::ApplicationWindow) -> Rc<Self> {
        Rc::new(Self { window: window.clone(), nav: adw::NavigationView::new(), toasts: adw::ToastOverlay::new(), confetti: Confetti::default(), list: RefCell::default(), stars: RefCell::default(), have: RefCell::new(data::installed()), busy: RefCell::default(), offline: Cell::new(false), watchers: RefCell::default() })
    }

    /// Calls `f` now and after every change, as long as `w` exists.
    pub fn watch(self: &Rc<Self>, w: &impl IsA<gtk::Widget>, f: impl Fn(&Rc<Shop>) + 'static) {
        f(self);
        self.watchers.borrow_mut().push((w.upcast_ref::<gtk::Widget>().downgrade(), Rc::new(f)));
    }

    pub fn changed(self: &Rc<Self>) {
        self.watchers.borrow_mut().retain(|w| w.0.upgrade().is_some());
        let all: Vec<_> = self.watchers.borrow().iter().map(|w| w.1.clone()).collect();
        all.iter().for_each(|f| f(self));
    }

    pub fn app(&self, id: &str) -> Option<App> {
        self.list.borrow().app(id).cloned()
    }

    pub fn stars_of(&self, id: &str) -> Stars {
        self.stars.borrow().get(id).copied().unwrap_or_default()
    }

    pub fn developer(&self, key: &str) -> satchel_store::Developer {
        self.list.borrow().developers.get(key).cloned().unwrap_or_default()
    }

    pub fn now(&self, a: &App) -> Now {
        if let Some(p) = self.busy.borrow().get(&a.id) {
            return Now::Busy(*p);
        }
        match self.have.borrow().get(&a.id) {
            Some(i) if data::has_update(a, i) => Now::Update,
            Some(_) => Now::Open,
            None if data::fits(a) => Now::Get,
            None => Now::Not,
        }
    }

    pub fn updates(&self) -> Vec<App> {
        let have = self.have.borrow();
        self.list.borrow().apps.iter().filter(|a| have.get(&a.id).is_some_and(|i| data::has_update(a, i))).cloned().collect()
    }

    pub fn say(&self, text: &str) {
        self.toasts.add_toast(adw::Toast::builder().title(glib::markup_escape_text(text)).timeout(4).build());
    }

    pub fn problem(&self, p: &Problem) {
        self.toasts.add_toast(adw::Toast::builder().title(glib::markup_escape_text(&satchel_text::problem(p))).timeout(8).build());
    }

    pub fn press(self: &Rc<Self>, a: &App) {
        match self.now(a) {
            Now::Open => crate::look::open(&a.id),
            Now::Get | Now::Update => self.get(a),
            Now::Busy(_) | Now::Not => {}
        }
    }

    pub fn get(self: &Rc<Self>, a: &App) {
        let first = !self.have.borrow().contains_key(&a.id);
        self.busy.borrow_mut().insert(a.id.clone(), 0.0);
        self.changed();
        let (tell, hear) = async_channel::bounded::<f64>(1);
        let (me, id) = (Rc::downgrade(self), a.id.clone());
        glib::spawn_future_local(async move {
            while let Ok(p) = hear.recv().await {
                let Some(me) = me.upgrade() else { return };
                if let Some(b) = me.busy.borrow_mut().get_mut(&id) {
                    *b = p;
                }
                me.changed();
                glib::timeout_future(std::time::Duration::from_millis(60)).await;
            }
        });
        let (me, app, work) = (self.clone(), a.clone(), a.clone());
        background(move || data::get(&work, |p| { let _ = tell.try_send(p); }), move |r| {
            me.busy.borrow_mut().remove(&app.id);
            me.have.replace(data::installed());
            me.changed();
            match r {
                Ok(()) if first => {
                    me.confetti.throw();
                    let toast = adw::Toast::builder().title(glib::markup_escape_text(&fill("{n} is ready", &[("n", &app.name)]))).button_label(t("Open")).timeout(6).build();
                    toast.connect_button_clicked(move |_| crate::look::open(&app.id));
                    me.toasts.add_toast(toast);
                }
                Ok(()) => me.say(&fill("{n} was updated", &[("n", &app.name)])),
                Err(p) => me.problem(&p),
            }
        });
    }

    pub fn remove(self: &Rc<Self>, id: &str) {
        let (me, id) = (self.clone(), id.to_owned());
        background(move || data::remove(&id), move |ok| {
            if !ok {
                me.say(&t("The app could not be moved to the Trash."));
            }
            me.look_again();
        });
    }

    /// What is installed changed, maybe not through the store.
    pub fn look_again(self: &Rc<Self>) {
        let me = self.clone();
        background(data::installed, move |h| {
            me.have.replace(h);
            me.changed();
        });
    }

    pub fn load(self: &Rc<Self>, done: impl FnOnce(&Rc<Shop>, bool) + 'static) {
        let me = self.clone();
        background(data::new_list, move |r| {
            let mut fresh = false;
            match r {
                Ok(c) => {
                    fresh = c != **me.list.borrow();
                    me.offline.set(false);
                    if fresh {
                        me.list.replace(Rc::new(c.clone()));
                    }
                    background(move || data::tidy(&c), |_| {});
                }
                Err(p) => {
                    eprintln!("satchel-store: {p}");
                    me.offline.set(true);
                    if !me.list.borrow().apps.is_empty() {
                        me.problem(&p);
                    }
                }
            }
            done(&me, fresh);
            me.changed();
        });
        self.load_stars();
    }

    pub fn load_stars(self: &Rc<Self>) {
        let me = self.clone();
        background(data::stars, move |s| {
            me.stars.replace(s);
            me.changed();
        });
    }

    /// Puts a picture there once it is on this computer.
    pub fn picture(&self, p: &satchel_store::Picture, show: impl FnOnce(gtk::gdk::Texture) + 'static) {
        let p = p.clone();
        background(move || data::picture(&p).ok().and_then(|f| gtk::gdk::Texture::from_filename(f).ok()), move |t| {
            if let Some(t) = t {
                show(t);
            }
        });
    }

    pub fn icon(&self, a: &App, size: i32) -> gtk::Image {
        let i = gtk::Image::builder().icon_name("satchel-app").pixel_size(size).valign(gtk::Align::Center).build();
        let w = i.downgrade();
        self.picture(&a.icon, move |t| if let Some(i) = w.upgrade() { i.set_paintable(Some(&t)) });
        i
    }

    /// Get, Open, Update or how far it is.
    pub fn button(self: &Rc<Self>, a: &App, large: bool) -> gtk::Widget {
        let b = gtk::Button::builder().css_classes(if large { vec!["get", "large", "first"] } else { vec!["get"] }).valign(gtk::Align::Center).halign(gtk::Align::Center).build();
        let (ring, part) = look::ring(if large { 34 } else { 26 });
        ring.add_css_class("accent");
        let s = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).transition_duration(180).hhomogeneous(false).valign(gtk::Align::Center).build();
        s.add_named(&b, Some("button"));
        s.add_named(&ring, Some("ring"));
        let (me, app) = (Rc::downgrade(self), a.clone());
        b.connect_clicked(move |_| if let Some(me) = me.upgrade() { me.press(&app) });
        let (w, app) = (s.downgrade(), a.clone());
        self.watch(&s, move |me| {
            let Some(s) = w.upgrade() else { return };
            let now = me.now(&app);
            s.set_visible_child_name(if matches!(now, Now::Busy(_)) { "ring" } else { "button" });
            b.set_sensitive(now != Now::Not);
            match now {
                Now::Busy(p) => {
                    part.set(p);
                    ring.queue_draw();
                }
                Now::Get => b.set_label(&t("Get")),
                Now::Update => b.set_label(&t("Update")),
                Now::Open => b.set_label(&t("Open")),
                Now::Not => b.set_label(&t("Not for this computer")),
            }
        });
        s.upcast()
    }
}
