//! Chronos: backups of the whole computer to a MAN Chronos Disk.
//! The app shows what the backup service is doing (it reads the status file
//! every two seconds) and changes settings through the system helper.
use crate::backend;
use crate::chronosui::{self, date_text, tr_freq, Host, H};
use crate::i18n::{tr, trf};
use crate::ui::*;
use adw::prelude::*;
use gtk::{gio, glib};
use man_common::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct Ctx {
    window: adw::ApplicationWindow,
    nav: adw::NavigationView,
    toasts: adw::ToastOverlay,
    host: H,
    stack: gtk::Stack,
    now: gtk::Button,
    title: gtk::Label,
    status: gtk::Label,
    progress: gtk::ProgressBar,
    progress_text: gtk::Label,
    disk_row: adw::ActionRow,
    oldest_row: adw::ActionRow,
    next_row: adw::ActionRow,
    freq: adw::ComboRow,
    internal_banner: adw::Banner,
    loading: Cell<bool>,
    last: RefCell<(ChronosConfig, ChronosStatus)>,
}

type C = Rc<Ctx>;

fn read_config() -> ChronosConfig {
    std::fs::read_to_string(CHRONOS_CONFIG).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn read_status() -> ChronosStatus {
    std::fs::read_to_string(CHRONOS_STATUS).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Is the backup disk plugged in? (Its partition shows up with this UUID.)
fn disk_connected(uuid: &str) -> bool {
    std::path::Path::new("/dev/disk/by-uuid").join(uuid).exists()
}

fn spawn(argv: &[&str]) {
    let os: Vec<&std::ffi::OsStr> = argv.iter().map(std::ffi::OsStr::new).collect();
    if let Err(e) = gio::Subprocess::newv(&os, gio::SubprocessFlags::NONE) {
        eprintln!("man-chronos: {}: {e}", argv[0]);
    }
}

fn row(title: &str, icon_name: &str) -> adw::ActionRow {
    let r = adw::ActionRow::builder().title(title).build();
    r.add_prefix(&icon(icon_name));
    r
}

impl Ctx {
    fn toast(&self, t: &str) {
        self.toasts.add_toast(adw::Toast::new(t));
    }

    fn refresh(&self) {
        let cfg = read_config();
        let st = read_status();
        {
            let last = self.last.borrow();
            if last.0 == cfg && last.1 == st && self.stack.visible_child_name().is_some() {
                // Only the "next backup" text moves with the clock.
                self.update_next(&cfg, &st);
                return;
            }
        }
        *self.last.borrow_mut() = (cfg.clone(), st.clone());
        let Some(disk) = cfg.disk.clone() else {
            self.stack.set_visible_child_name("off");
            self.now.set_visible(false);
            self.internal_banner.set_revealed(false);
            return;
        };
        self.stack.set_visible_child_name("on");
        self.now.set_visible(true);
        self.internal_banner.set_revealed(disk.internal);
        let running = st.state == ChronosState::Running;
        self.now.set_sensitive(!running);
        self.progress.set_visible(running);
        self.progress_text.set_visible(running);
        if running {
            self.title.set_label(tr("Backing Up…"));
            if st.total > 0 {
                self.progress.set_fraction((st.done as f64 / st.total as f64).min(0.99));
                self.progress_text.set_label(&trf("{phase} · {done} of about {total}", &[("phase", &crate::i18n::tr_dyn(&st.phase)), ("done", &human_size(st.done)), ("total", &human_size(st.total))]));
            } else {
                self.progress.pulse();
                let phase = crate::i18n::tr_dyn(&st.phase);
                self.progress_text.set_label(&if st.done > 0 { trf("{phase} · {done} copied", &[("phase", &phase), ("done", &human_size(st.done))]) } else { phase });
            }
        } else {
            self.title.set_label(if st.last_error.is_some() { tr("The Last Backup Did Not Work") } else { tr("Backups Are On") });
        }
        let latest = match &st.last_success {
            Some(t) => trf("Latest backup: {date}", &[("date", &date_text(t))]),
            None => tr("No backup yet").to_string(),
        };
        let status = match (&st.last_error, running) {
            (Some(e), false) => format!("{latest}\n{}", crate::i18n::tr_dyn(e)),
            _ => latest,
        };
        self.status.set_label(&status);

        let connected = disk_connected(&disk.uuid);
        self.disk_row.set_title(&glib::markup_escape_text(&disk.name));
        let place = if disk.internal { tr("Inside this computer") } else { tr("External disk") };
        let space = if st.disk_size > 0 { trf("{free} free of {size}", &[("free", &human_size(st.disk_free)), ("size", &human_size(st.disk_size))]) } else { String::new() };
        let mut sub = vec![place.to_string()];
        if !connected {
            sub.push(tr("not connected").to_string());
        } else if !space.is_empty() {
            sub.push(space);
        }
        if disk.encrypted {
            sub.push(tr("protected with a password").to_string());
        }
        self.disk_row.set_subtitle(&sub.join(" · "));
        self.oldest_row.set_subtitle(&match &st.oldest {
            Some(t) => trf("{date} · {count} backups", &[("date", &date_text(t)), ("count", &st.count)]),
            None => tr("None yet").to_string(),
        });
        self.loading.set(true);
        self.freq.set_selected(Frequency::ALL.iter().position(|f| *f == cfg.frequency).unwrap_or(0) as u32);
        self.loading.set(false);
        self.update_next(&cfg, &st);
    }

    fn update_next(&self, cfg: &ChronosConfig, st: &ChronosStatus) {
        let Some(disk) = &cfg.disk else { return };
        let text = if st.state == ChronosState::Running {
            tr("Now").to_string()
        } else if cfg.frequency == Frequency::Manual {
            tr("When you choose Back Up Now").to_string()
        } else if !disk_connected(&disk.uuid) {
            tr("When the backup disk is connected").to_string()
        } else {
            let interval = cfg.frequency.interval().unwrap_or(3600) as i64;
            let last = st.last_success.as_deref().and_then(|t| glib::DateTime::from_iso8601(t, None).ok());
            let now = glib::DateTime::now_utc().ok();
            match (last, now) {
                (Some(l), Some(n)) => {
                    let wait = l.to_unix() + interval - n.to_unix();
                    if wait <= 60 * 5 {
                        tr("Within an hour").to_string()
                    } else if wait < 3600 {
                        trf("In about {n} minutes", &[("n", &(wait / 60).max(1))])
                    } else if wait < 2 * 86_400 {
                        trf("In about {n} hours", &[("n", &((wait + 1800) / 3600))])
                    } else {
                        trf("In about {n} days", &[("n", &((wait + 43_200) / 86_400))])
                    }
                }
                _ => tr("Within an hour").to_string(),
            }
        };
        self.next_row.set_subtitle(&text);
    }
}

fn back_up_now(ctx: &C) {
    ctx.now.set_sensitive(false);
    spawn(&["systemctl", "start", "--no-block", CHRONOS_NOW_UNIT]);
    ctx.toast(tr("The backup is starting."));
}

fn browse(ctx: &C) {
    let ctx = ctx.clone();
    glib::spawn_future_local(async move {
        match backend::call(&Request::ChronosBrowse, |_| {}).await {
            Ok(path) => {
                let uri = gio::File::for_path(&path).uri();
                if let Err(e) = gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>) {
                    ctx.toast(&e.to_string());
                }
            }
            Err(f) => ctx.toast(&f.message),
        }
    });
}

fn restore_info(ctx: &C) {
    let d = adw::AlertDialog::new(
        Some(tr("Restore the Whole Computer")),
        Some(tr("To bring everything back to an earlier backup, restart the computer and hold Alt (Option on a Mac keyboard). Choose MAN Recovery, then “Restore Chronos Backup”.\n\nTo get back a single file or folder, use Browse Backups instead.")),
    );
    d.add_response("ok", tr("_OK"));
    d.present(Some(&ctx.window));
}

fn stop(ctx: &C) {
    let d = adw::AlertDialog::new(Some(tr("Turn Off Backups?")), Some(tr("Chronos stops backing up this computer. The backups already on the disk stay there.")));
    d.add_response("cancel", tr("_Cancel"));
    d.add_response("stop", tr("_Turn Off"));
    d.set_response_appearance("stop", adw::ResponseAppearance::Destructive);
    let window = ctx.window.clone();
    let ctx = ctx.clone();
    d.connect_response(None, move |_, r| {
        if r != "stop" {
            return;
        }
        let ctx = ctx.clone();
        glib::spawn_future_local(async move {
            match backend::call(&Request::ChronosStop, |_| {}).await {
                Ok(m) => ctx.toast(&crate::i18n::tr_dyn(&m)),
                Err(f) => ctx.toast(&f.message),
            }
            ctx.refresh();
        });
    });
    d.present(Some(&window));
}

fn choose_disk(ctx: &C) {
    let on_done: Rc<dyn Fn()> = {
        let ctx = ctx.clone();
        Rc::new(move || {
            ctx.nav.pop_to_tag("main");
            ctx.refresh();
            ctx.toast(tr("Chronos is ready. Your first backup starts now."));
        })
    };
    chronosui::setup_start(&ctx.host, on_done);
}

fn main_page(ctx_parts: &MainParts) -> adw::NavigationPage {
    let tv = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    header.pack_start(&ctx_parts.now);
    tv.add_top_bar(&header);
    tv.add_top_bar(&ctx_parts.banner);
    tv.set_content(Some(&ctx_parts.stack));
    adw::NavigationPage::builder().title(tr("Chronos")).tag("main").child(&tv).build()
}

struct MainParts {
    now: gtk::Button,
    banner: adw::Banner,
    stack: gtk::Stack,
}

pub fn run(app: &adw::Application) {
    load_css();
    chronosui::load_css();
    let window = adw::ApplicationWindow::builder().application(app).title(tr("Chronos")).default_width(640).default_height(720).width_request(360).height_request(400).build();
    let nav = adw::NavigationView::new();
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&nav));
    window.set_content(Some(&toasts));

    // Off: one big invitation.
    let off = adw::StatusPage::builder()
        .icon_name("com.man.Chronos")
        .title(tr("Back Up Your Whole Computer"))
        .description(tr("Chronos keeps copies of your files, apps and settings on a backup disk, every hour by itself. If something goes wrong, or you get a new computer, you can bring everything back."))
        .build();
    let choose = pill(tr("_Choose Backup Disk…"), Some("suggested-action"));
    off.set_child(Some(&choose));

    // On: status and settings.
    let prefs = adw::PreferencesPage::new();
    let top = adw::PreferencesGroup::new();
    let hero = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).margin_bottom(6).build();
    let img = gtk::Image::from_icon_name("com.man.Chronos");
    img.set_pixel_size(96);
    hero.append(&img);
    let title = label(tr("Backups Are On"), &["title-1"]);
    let status = label("", &["dim-label"]);
    let progress = gtk::ProgressBar::builder().visible(false).margin_top(6).build();
    progress.add_css_class("install-progress");
    let progress_text = label("", &["dim-label", "caption"]);
    progress_text.set_visible(false);
    hero.append(&title);
    hero.append(&status);
    hero.append(&progress);
    hero.append(&progress_text);
    top.add(&hero);
    prefs.add(&top);

    let disk_group = adw::PreferencesGroup::builder().title(tr("Backup Disk")).build();
    let disk_row = row("", "com.man.ChronosDrive-symbolic");
    let change = gtk::Button::builder().label(tr("Change…")).valign(gtk::Align::Center).build();
    change.add_css_class("flat");
    disk_row.add_suffix(&change);
    let oldest_row = row(tr("Oldest Backup"), "document-open-recent-symbolic");
    disk_group.add(&disk_row);
    disk_group.add(&oldest_row);
    prefs.add(&disk_group);

    let when = adw::PreferencesGroup::builder().title(tr("Schedule")).build();
    let freq_model = gtk::StringList::new(&Frequency::ALL.iter().map(|f| tr_freq(*f)).collect::<Vec<_>>());
    let freq = adw::ComboRow::builder().title(tr("Back Up Automatically")).model(&freq_model).build();
    freq.add_prefix(&icon("alarm-symbolic"));
    let next_row = row(tr("Next Backup"), "preferences-system-time-symbolic");
    when.add(&freq);
    when.add(&next_row);
    prefs.add(&when);

    let get = adw::PreferencesGroup::builder().title(tr("Get Things Back")).build();
    let browse_row = adw::ActionRow::builder().title(tr("Browse Backups")).subtitle(tr("Open your backups in Files and copy back what you need")).activatable(true).build();
    browse_row.add_prefix(&icon("folder-open-symbolic"));
    browse_row.add_suffix(&icon("go-next-symbolic"));
    let restore_row = adw::ActionRow::builder().title(tr("Restore the Whole Computer")).subtitle(tr("Bring everything back to an earlier backup")).activatable(true).build();
    restore_row.add_prefix(&icon("edit-undo-symbolic"));
    restore_row.add_suffix(&icon("go-next-symbolic"));
    get.add(&browse_row);
    get.add(&restore_row);
    prefs.add(&get);

    let off_group = adw::PreferencesGroup::new();
    let turn_off = gtk::Button::builder().label(tr("Turn Off Backups…")).halign(gtk::Align::Center).build();
    turn_off.add_css_class("pill");
    off_group.add(&turn_off);
    prefs.add(&off_group);

    let stack = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).build();
    stack.add_named(&off, Some("off"));
    stack.add_named(&prefs, Some("on"));

    let now = gtk::Button::builder().label(tr("Back Up Now")).visible(false).build();
    now.add_css_class("suggested-action");
    let banner = adw::Banner::builder().title(tr("This backup disk is inside the computer. An external disk also keeps you safe if the computer breaks.")).build();
    let parts = MainParts { now: now.clone(), banner: banner.clone(), stack: stack.clone() };
    nav.add(&main_page(&parts));

    let busy = Rc::new(Cell::new(false));
    let host: H = {
        let t = toasts.clone();
        Rc::new(Host {
            nav: nav.clone(),
            window: window.clone().upcast(),
            toast: Rc::new(move |m: &str| t.add_toast(adw::Toast::new(m))),
            page: Rc::new(|tag: &str, title: &str, content: &gtk::Widget, bottom: Option<&gtk::Widget>| {
                let clamp = adw::Clamp::builder().maximum_size(560).child(content).margin_start(18).margin_end(18).margin_top(12).margin_bottom(18).build();
                let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&clamp).build();
                page(title, tag, &scroll, bottom)
            }),
            busy: busy.clone(),
        })
    };
    let ctx: C = Rc::new(Ctx {
        window: window.clone(),
        nav: nav.clone(),
        toasts,
        host,
        stack,
        now: now.clone(),
        title,
        status,
        progress,
        progress_text,
        disk_row,
        oldest_row,
        next_row,
        freq: freq.clone(),
        internal_banner: banner,
        loading: Cell::new(false),
        last: RefCell::default(),
    });
    {
        let ctx = ctx.clone();
        choose.connect_clicked(move |_| choose_disk(&ctx));
    }
    {
        let ctx = ctx.clone();
        change.connect_clicked(move |_| choose_disk(&ctx));
    }
    {
        let ctx = ctx.clone();
        now.connect_clicked(move |_| back_up_now(&ctx));
    }
    {
        let ctx = ctx.clone();
        browse_row.connect_activated(move |_| browse(&ctx));
    }
    {
        let ctx = ctx.clone();
        restore_row.connect_activated(move |_| restore_info(&ctx));
    }
    {
        let ctx = ctx.clone();
        turn_off.connect_clicked(move |_| stop(&ctx));
    }
    {
        let ctx = ctx.clone();
        freq.connect_selected_notify(move |row| {
            if ctx.loading.get() {
                return;
            }
            let frequency = Frequency::ALL[row.selected() as usize % Frequency::ALL.len()];
            let ctx = ctx.clone();
            glib::spawn_future_local(async move {
                if let Err(f) = backend::call(&Request::ChronosSetFrequency { frequency }, |_| {}).await {
                    ctx.toast(&f.message);
                }
                ctx.last.borrow_mut().0 = ChronosConfig::default();
                ctx.refresh();
            });
        });
    }
    {
        let busy = busy.clone();
        let t = ctx.toasts.clone();
        window.connect_close_request(move |_| {
            if busy.get() {
                t.add_toast(adw::Toast::new(tr("Please wait until the backup disk is ready.")));
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
    }
    ctx.refresh();
    {
        let ctx = ctx.clone();
        glib::timeout_add_local(std::time::Duration::from_secs(2), move || {
            ctx.refresh();
            glib::ControlFlow::Continue
        });
    }
    window.present();
}

pub fn main() -> glib::ExitCode {
    crate::drawing::start();
    let app = adw::Application::builder().application_id("com.man.Chronos").build();
    app.connect_activate(|app| {
        if let Some(w) = app.active_window() {
            w.present();
        } else {
            run(app);
        }
    });
    app.run()
}
