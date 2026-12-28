//! Small things the pages are made of.
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene};
use std::cell::{Cell, RefCell};

pub fn css() {
    let d = gdk::Display::default().expect("a desktop");
    let p = gtk::CssProvider::new();
    p.load_from_string(include_str!("../data/style.css"));
    gtk::style_context_add_provider_for_display(&d, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    let p = gtk::CssProvider::new();
    p.load_from_string(include_str!("../data/buttons.css"));
    gtk::style_context_add_provider_for_display(&d, &p, gtk::STYLE_PROVIDER_PRIORITY_USER + 1);
}

/// Opens an app in front of the store.
pub fn open(id: &str) {
    let token = gdk::Display::default().and_then(|d| d.app_launch_context().startup_notify_id(None::<&gtk::gio::AppInfo>, &[]));
    crate::data::open(id, token.map(Into::into));
}

/// Does the desktop draw the frame and the panels?
pub fn on_man() -> bool {
    std::fs::read_to_string(glib::user_config_dir().join("gtk-4.0/gtk.css")).is_ok_and(|c| c.contains("MAN Glass: begin"))
}

pub fn column(space: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, space)
}

pub fn row(space: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Horizontal, space)
}

pub fn label(text: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::builder().label(text).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
    class.split(' ').filter(|c| !c.is_empty()).for_each(|c| l.add_css_class(c));
    l
}

pub fn words(text: &str, class: &str) -> gtk::Label {
    let l = label(text, class);
    l.set_ellipsize(gtk::pango::EllipsizeMode::None);
    l.set_wrap(true);
    l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    l
}

pub fn empty(b: &impl IsA<gtk::Widget>) {
    while let Some(c) = b.first_child() {
        c.unparent();
    }
}

/// Does `work` beside the window, then gives its result to `done`.
pub fn background<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(T) + 'static) {
    glib::spawn_future_local(async move {
        if let Ok(r) = gtk::gio::spawn_blocking(work).await {
            done(r);
        }
    });
}

/// "How many of five", in halves.
pub fn stars(average: f64, size: i32) -> gtk::Box {
    let b = row(1);
    b.add_css_class("stars");
    if average == 0.0 {
        b.add_css_class("none");
    }
    let halves = (average * 2.0).round() as i32;
    for n in 0..5 {
        let icon = match halves - n * 2 { i32::MIN..=0 => "non-starred-symbolic", 1 => "semi-starred-symbolic", _ => "starred-symbolic" };
        b.append(&gtk::Image::builder().icon_name(icon).pixel_size(size).build());
    }
    b
}

/// A ring that fills while something is loaded.
pub fn ring(size: i32) -> (gtk::DrawingArea, std::rc::Rc<Cell<f64>>) {
    let part = std::rc::Rc::new(Cell::new(0.0f64));
    let a = gtk::DrawingArea::builder().content_width(size).content_height(size).halign(gtk::Align::Center).valign(gtk::Align::Center).build();
    let p = part.clone();
    a.set_draw_func(move |a, c, w, h| {
        let (x, y, r) = (w as f64 / 2.0, h as f64 / 2.0, w.min(h) as f64 / 2.0 - 2.5);
        let color = a.color();
        c.set_line_width(3.0);
        c.set_line_cap(gtk::cairo::LineCap::Round);
        c.set_source_rgba(color.red() as f64, color.green() as f64, color.blue() as f64, 0.2);
        c.arc(x, y, r, 0.0, std::f64::consts::TAU);
        let _ = c.stroke();
        let from = -std::f64::consts::FRAC_PI_2;
        c.set_source_rgba(color.red() as f64, color.green() as f64, color.blue() as f64, 1.0);
        c.arc(x, y, r, from, from + std::f64::consts::TAU * p.get().clamp(0.03, 1.0));
        let _ = c.stroke();
    });
    (a, part)
}

mod imp {
    use super::*;

    pub struct Piece {
        pub at: (f32, f32),
        pub speed: (f32, f32),
        pub turn: f32,
        pub color: gdk::RGBA,
    }

    /// Lies over the window and throws confetti when an app has arrived.
    #[derive(Default)]
    pub struct Confetti {
        pub pieces: RefCell<Vec<Piece>>,
        pub start: Cell<i64>,
        pub now: Cell<f32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Confetti {
        const NAME: &'static str = "StoreConfetti";
        type Type = super::Confetti;
        type ParentType = gtk::Widget;
    }
    impl ObjectImpl for Confetti {}
    impl WidgetImpl for Confetti {
        fn snapshot(&self, s: &gtk::Snapshot) {
            let t = self.now.get();
            for p in self.pieces.borrow().iter() {
                // Thrown up, slowed by the air, falling.
                let x = p.at.0 + p.speed.0 * (1.0 - (-1.6 * t).exp()) / 1.6;
                let y = p.at.1 + p.speed.1 * (1.0 - (-1.6 * t).exp()) / 1.6 + 260.0 * t * t;
                s.save();
                s.translate(&graphene::Point::new(x, y));
                s.rotate(p.turn * (1.0 + t * 3.0));
                s.scale(1.0, (t * 9.0 + p.turn).cos().abs().max(0.15));
                let mut c = p.color;
                c.set_alpha((2.4 - t).clamp(0.0, 1.0));
                s.append_color(&c, &graphene::Rect::new(-5.0, -3.0, 10.0, 6.0));
                s.restore();
            }
        }
    }
}

glib::wrapper! {
    pub struct Confetti(ObjectSubclass<imp::Confetti>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Default for Confetti {
    fn default() -> Self {
        glib::Object::builder().property("can-target", false).property("hexpand", true).property("vexpand", true).build()
    }
}

impl Confetti {
    pub fn throw(&self) {
        // A hidden desktop has no animations; the tests want to see it anyway.
        let test = cfg!(debug_assertions) && std::env::var_os("STORE_CONFETTI").is_some();
        if !test && !gtk::Settings::default().is_some_and(|s| s.is_gtk_enable_animations()) {
            return;
        }
        let i = self.imp();
        let (w, h) = (self.width() as f32, self.height() as f32);
        let colors = ["#3f8cff", "#f0568c", "#f5a524", "#24b47e", "#7b61ff", "#ffffff"].map(|c| gdk::RGBA::parse(c).unwrap());
        let mut r = seed();
        let mut next = move |from: f32, to: f32| {
            r ^= r << 13;
            r ^= r >> 7;
            r ^= r << 17;
            from + (to - from) * ((r >> 40) as f32 / (1u64 << 24) as f32)
        };
        let pieces = (0..110).map(|n| {
            let left = n % 2 == 0;
            imp::Piece { at: (if left { 0.0 } else { w }, h * 0.75), speed: (next(180.0, 1100.0) * if left { 1.0 } else { -1.0 }, next(-1300.0, -500.0)), turn: next(0.0, 180.0), color: colors[n % colors.len()] }
        }).collect();
        let running = !i.pieces.replace(pieces).is_empty();
        i.start.set(0);
        i.now.set(0.0);
        if running {
            return;
        }
        self.add_tick_callback(|me, clock| {
            let i = me.imp();
            if i.start.get() == 0 {
                i.start.set(clock.frame_time());
            }
            i.now.set((clock.frame_time() - i.start.get()) as f32 / 1e6);
            me.queue_draw();
            if i.now.get() > 2.4 {
                i.pieces.borrow_mut().clear();
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
    }
}

/// A number that is different each time.
pub fn seed() -> u64 {
    (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}
