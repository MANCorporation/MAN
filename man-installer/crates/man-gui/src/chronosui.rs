//! Chronos screens shared by the Chronos app, MAN Setup and MAN Recovery:
//! choosing a backup disk ("setup") and bringing a backup back ("restore").
//! Each host gives its own way of making pages, so they look like the rest
//! of that app.
use crate::backend;
use crate::i18n::{tr, trf};
use crate::ui::*;
use adw::prelude::*;
use gtk::glib;
use man_common::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Makes a page: (tag, title, content, bottom bar).
pub type PageFn = Rc<dyn Fn(&str, &str, &gtk::Widget, Option<&gtk::Widget>) -> adw::NavigationPage>;

pub struct Host {
    pub nav: adw::NavigationView,
    /// For dialogs.
    pub window: gtk::Widget,
    pub toast: Rc<dyn Fn(&str)>,
    pub page: PageFn,
    pub busy: Rc<Cell<bool>>,
}

pub type H = Rc<Host>;

const CSS: &str = r#"
.chronos-hero { -gtk-icon-size: 96px; }
.chronos-title { font-weight: 800; font-size: 1.5em; }
.chronos-choice { padding: 6px 0; }
.chronos-choice image.choice-icon { -gtk-icon-size: 32px; }
"#;

pub fn load_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(CSS);
    if let Some(display) = gtk::gdk::Display::default() {
        #[allow(deprecated)]
        gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
    }
}

fn vbox(spacing: i32) -> gtk::Box {
    gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(spacing).build()
}

pub fn heading(icon_name: &str, title: &str, description: &str) -> gtk::Box {
    let b = vbox(10);
    b.set_margin_top(6);
    b.set_margin_bottom(12);
    let img = gtk::Image::from_icon_name(icon_name);
    img.add_css_class("chronos-hero");
    b.append(&img);
    b.append(&label(title, &["chronos-title"]));
    if !description.is_empty() {
        b.append(&label(description, &["dim-label"]));
    }
    b
}

fn list() -> gtk::ListBox {
    let l = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).build();
    l.add_css_class("boxed-list");
    l
}

fn choice_row(icon_name: &str, title: &str, subtitle: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(glib::markup_escape_text(title)).subtitle(glib::markup_escape_text(subtitle)).activatable(true).build();
    row.add_css_class("chronos-choice");
    let img = gtk::Image::from_icon_name(icon_name);
    img.add_css_class("choice-icon");
    row.add_prefix(&img);
    row.add_suffix(&icon("go-next-symbolic"));
    row
}

/// "Today, 14:02", "Yesterday, 09:15", "3 November 2026, 18:40".
pub fn date_text(rfc: &str) -> String {
    let Some(d) = glib::DateTime::from_iso8601(rfc, None).ok().and_then(|d| d.to_local().ok()) else {
        return rfc.replace('T', " ").replace('Z', "");
    };
    let time = d.format("%H:%M").map(|s| s.to_string()).unwrap_or_default();
    let today = glib::DateTime::now_local().ok();
    let day = |x: &glib::DateTime| (x.year(), x.day_of_year());
    if let Some(t) = today {
        if day(&t) == day(&d) {
            return trf("Today, {time}", &[("time", &time)]);
        }
        if let Ok(y) = t.add_days(-1) {
            if day(&y) == day(&d) {
                return trf("Yesterday, {time}", &[("time", &time)]);
            }
        }
    }
    d.format("%e %B %Y, %H:%M").map(|s| s.trim().to_string()).unwrap_or_default()
}

/// "22 November 2026, 13:31" (for sentences, where "Today" reads oddly).
pub fn date_full(rfc: &str) -> String {
    glib::DateTime::from_iso8601(rfc, None)
        .ok()
        .and_then(|d| d.to_local().ok())
        .and_then(|d| d.format("%e %B %Y, %H:%M").ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| rfc.replace('T', " ").replace('Z', ""))
}

fn disk_icon(d: &Disk) -> &'static str {
    if d.removable || d.transport == "usb" { "drive-removable-media-symbolic" } else { "drive-harddisk-symbolic" }
}

fn where_text(d: &Disk) -> &'static str {
    if d.removable || d.transport == "usb" { tr("External disk") } else { tr("Inside this computer") }
}

fn fail_dialog(host: &H, title: &str, f: &backend::Failure) {
    let d = adw::AlertDialog::new(Some(title), Some(&f.message));
    d.add_response("ok", tr("_OK"));
    d.present(Some(&host.window));
}

/// A page with a progress bar. Returns the page and a setter (fraction ≤ 0 = pulse).
fn working_page(host: &H, icon_name: &str, title: &str, note: &str) -> (adw::NavigationPage, Rc<dyn Fn(f64, &str)>) {
    let content = vbox(18);
    content.append(&heading(icon_name, title, note));
    let bar = gtk::ProgressBar::new();
    bar.add_css_class("install-progress");
    let detail = label("", &["dim-label"]);
    content.append(&bar);
    content.append(&detail);
    let page = (host.page)("chronos-working", title, content.upcast_ref(), None);
    page.set_can_pop(false);
    let pulse = {
        let bar = bar.clone();
        glib::timeout_add_local(std::time::Duration::from_millis(300), move || {
            if bar.fraction() == 0.0 {
                bar.pulse();
            }
            glib::ControlFlow::Continue
        })
    };
    let pulse = Rc::new(RefCell::new(Some(pulse)));
    {
        let pulse = pulse.clone();
        page.connect_hidden(move |_| {
            if let Some(id) = pulse.borrow_mut().take() {
                id.remove();
            }
        });
    }
    let set: Rc<dyn Fn(f64, &str)> = Rc::new(move |f: f64, text: &str| {
        if f > 0.0 {
            if let Some(id) = pulse.borrow_mut().take() {
                id.remove();
            }
            bar.set_fraction(f.min(1.0));
        }
        if !text.is_empty() {
            detail.set_label(&crate::i18n::tr_dyn(text));
        }
    });
    (page, set)
}

fn waiting_page(host: &H, title: &str, text: &str) -> adw::NavigationPage {
    let content = vbox(18);
    content.append(&heading("com.man.Chronos", title, text));
    content.append(&adw::Spinner::builder().halign(gtk::Align::Center).height_request(48).width_request(48).build());
    (host.page)("chronos-wait", title, content.upcast_ref(), None)
}

async fn probe() -> Result<ChronosProbe, backend::Failure> {
    let mut found = None;
    backend::call(&Request::ChronosProbe, |ev| {
        if let Event::Chronos { probe } = ev {
            found = Some(probe.clone());
        }
    })
    .await?;
    Ok(found.unwrap_or_default())
}

/// Put `page` in place of the page on top (or show it first).
fn replace_top(nav: &adw::NavigationView, page: &adw::NavigationPage) {
    let stack = nav.navigation_stack();
    let mut pages: Vec<adw::NavigationPage> = (0..stack.n_items()).filter_map(|i| stack.item(i).and_downcast::<adw::NavigationPage>()).collect();
    pages.pop();
    pages.push(page.clone());
    nav.replace(&pages);
}

/// Leave the top page (when it is not the only one).
fn drop_top(nav: &adw::NavigationView) {
    let stack = nav.navigation_stack();
    if stack.n_items() > 1 {
        let mut pages: Vec<adw::NavigationPage> = (0..stack.n_items()).filter_map(|i| stack.item(i).and_downcast::<adw::NavigationPage>()).collect();
        pages.pop();
        nav.replace(&pages);
    }
}

// ─────────────────────────── Setup: choosing a disk ───────────────────────────

/// Choose and prepare a backup disk. `on_done` runs after Chronos is set up.
pub fn setup_start(host: &H, on_done: Rc<dyn Fn()>) {
    load_css();
    let wait = waiting_page(host, tr("Back Up This Computer"), tr("Looking for disks…"));
    if host.nav.visible_page().is_none() {
        host.nav.add(&wait);
    } else {
        host.nav.push(&wait);
    }
    setup_probe(host, on_done);
}

fn setup_probe(host: &H, on_done: Rc<dyn Fn()>) {
    let host = host.clone();
    glib::spawn_future_local(async move {
        match probe().await {
            Ok(p) => replace_top(&host.nav, &choose_page(&host, Rc::new(p), on_done)),
            Err(f) => {
                drop_top(&host.nav);
                fail_dialog(&host, tr("Disks Could Not Be Read"), &f);
            }
        }
    });
}

fn choose_page(host: &H, p: Rc<ChronosProbe>, on_done: Rc<dyn Fn()>) -> adw::NavigationPage {
    let content = vbox(18);
    content.append(&heading(
        "com.man.Chronos",
        tr("Choose a Backup Disk"),
        tr("Chronos keeps copies of everything on this computer: your files, apps and settings. An external disk is best: if this computer breaks, your backups are safe."),
    ));
    let rows = list();
    let mut any = false;
    for d in &p.existing {
        any = true;
        let sub = if d.internal { tr("Already has backups · inside this computer") } else { tr("Already has backups") };
        let row = choice_row("com.man.ChronosDrive", &format!("{} — {}", CHRONOS_NAME, d.name), &format!("{} · {}", sub, human_size(d.size)));
        let (host, d, on_done) = (host.clone(), d.clone(), on_done.clone());
        row.connect_activated(move |_| {
            let target = ChronosTarget::Existing { device: d.device.clone() };
            if d.encrypted {
                host.nav.push(&protect_page(&host, target, d.name.clone(), None, Protect::Existing, on_done.clone()));
            } else {
                host.nav.push(&protect_page(&host, target, d.name.clone(), None, Protect::None, on_done.clone()));
            }
        });
        rows.append(&row);
    }
    for d in &p.disks {
        any = true;
        let row = choice_row(disk_icon(d), &d.model, &format!("{} · {}", where_text(d), human_size(d.size)));
        let (host, d, p, on_done) = (host.clone(), d.clone(), p.clone(), on_done.clone());
        row.connect_activated(move |_| host.nav.push(&how_page(&host, &p, Some(d.clone()), on_done.clone())));
        rows.append(&row);
    }
    let sys_free = p.system_disk.as_ref().and_then(|d| d.largest_free()).filter(|f| f.size >= CHRONOS_MIN);
    if p.shrinkable > 0 || sys_free.is_some() {
        any = true;
        let max = sys_free.map(|f| f.size).unwrap_or(0).max(p.shrinkable);
        let row = choice_row("computer-symbolic", tr("This Computer’s Disk"), &trf("A backup partition of up to {size}. Safe from mistakes, but not if the disk breaks.", &[("size", &human_size(max))]));
        let (host, p, on_done) = (host.clone(), p.clone(), on_done.clone());
        row.connect_activated(move |_| host.nav.push(&how_page(&host, &p, None, on_done.clone())));
        rows.append(&row);
    }
    if any {
        content.append(&rows);
    } else {
        content.append(&label(tr("No disk for backups was found. Connect an external disk (at least 16 GB), then look again."), &["dim-label"]));
    }
    let again = pill(tr("_Look Again"), None);
    {
        let (host, on_done) = (host.clone(), on_done.clone());
        again.connect_clicked(move |_| {
            replace_top(&host.nav, &waiting_page(&host, tr("Back Up This Computer"), tr("Looking for disks…")));
            setup_probe(&host, on_done.clone());
        });
    }
    content.append(&again);
    (host.page)("chronos-choose", tr("Choose a Backup Disk"), content.upcast_ref(), None)
}

/// Whole disk or a partition; `disk` None = this computer's own disk.
fn how_page(host: &H, p: &ChronosProbe, disk: Option<Disk>, on_done: Rc<dyn Fn()>) -> adw::NavigationPage {
    let content = vbox(18);
    let name = disk.as_ref().map(|d| d.model.clone()).unwrap_or_else(|| tr("This Computer’s Disk").to_string());
    content.append(&heading(disk.as_ref().map(disk_icon).unwrap_or("computer-symbolic"), &trf("How Should Chronos Use “{disk}”?", &[("disk", &name)]), ""));
    let rows = list();
    if let Some(d) = &disk {
        let whole = choice_row("drive-harddisk-symbolic", tr("Use the Whole Disk"), &trf("Best for a disk only for backups. Everything on it now ({size}) is erased.", &[("size", &human_size(d.size))]));
        let (host, d2, on_done2) = (host.clone(), d.clone(), on_done.clone());
        whole.connect_activated(move |_| {
            let target = ChronosTarget::WholeDisk { disk: d2.path.clone(), token: confirm_token(&d2) };
            let warn = trf("Everything on “{disk}” will be erased. This cannot be undone.", &[("disk", &d2.model)]);
            host.nav.push(&protect_page(&host, target, d2.model.clone(), Some(warn), Protect::New, on_done2.clone()));
        });
        rows.append(&whole);
    }
    // Free space, or (on MAN's disk) room taken from MAN's partition.
    let free = disk.as_ref().map(|d| d.largest_free()).unwrap_or_else(|| p.system_disk.as_ref().and_then(|d| d.largest_free())).filter(|f| f.size >= CHRONOS_MIN);
    let max = free.map(|f| f.size).unwrap_or(0).max(if disk.is_none() { p.shrinkable } else { 0 });
    let part = choice_row(
        "drive-multidisk-symbolic",
        tr("Make a Backup Partition"),
        &if max >= CHRONOS_MIN {
            trf("Keeps everything that is on the disk now. Up to {size} for backups.", &[("size", &human_size(max))])
        } else {
            tr("Needs at least 16 GB of free space on the disk. Make room in Disks first.").to_string()
        },
    );
    part.set_sensitive(max >= CHRONOS_MIN);
    {
        let (host, disk, p2) = (host.clone(), disk.clone(), (free, if disk.is_none() { p.shrinkable } else { 0 }, p.system_disk.clone()));
        part.connect_activated(move |_| host.nav.push(&size_page(&host, disk.clone(), p2.0, p2.1, p2.2.clone(), on_done.clone())));
    }
    rows.append(&part);
    content.append(&rows);
    if disk.is_none() || disk.as_ref().is_some_and(|d| !(d.removable || d.transport == "usb")) {
        let note = label(tr("Backups inside this computer protect you from mistakes and broken updates, but not if the computer itself breaks or is lost. Add an external disk later for that."), &["dim-label"]);
        content.append(&note);
    }
    (host.page)("chronos-how", tr("Backup Disk"), content.upcast_ref(), None)
}

fn size_page(host: &H, disk: Option<Disk>, free: Option<FreeSpace>, shrinkable: u64, system_disk: Option<Disk>, on_done: Rc<dyn Fn()>) -> adw::NavigationPage {
    const GB: f64 = 1_000_000_000.0;
    let content = vbox(18);
    content.append(&heading("drive-multidisk-symbolic", tr("Size of the Backup Partition"), tr("More space keeps backups from further back. Chronos removes the oldest backups by itself when the space is full.")));
    let free_size = free.map(|f| f.size).unwrap_or(0);
    let use_free = free_size >= CHRONOS_MIN && free_size >= shrinkable;
    let max = if use_free { free_size } else { shrinkable };
    let max_gb = (max as f64 / GB).floor();
    let min_gb = (CHRONOS_MIN as f64 / GB).ceil();
    let rows = list();
    let spin = adw::SpinRow::with_range(min_gb, max_gb.max(min_gb), 1.0);
    spin.set_title(tr("Size in GB"));
    spin.set_value((max_gb / 2.0).max(min_gb).min(max_gb).round().max(min_gb));
    if !use_free {
        spin.set_subtitle(&trf("Taken from MAN’s free space. MAN keeps the rest ({size} free now).", &[("size", &human_size(shrinkable))]));
    }
    rows.append(&spin);
    content.append(&rows);
    let next = pill(tr("_Continue"), Some("suggested-action"));
    {
        let (host, spin) = (host.clone(), spin.clone());
        next.connect_clicked(move |_| {
            let bytes = (spin.value() * GB) as u64;
            let (target, name) = if use_free {
                let d = disk.clone().or_else(|| system_disk.clone()).expect("disk with free space");
                let f = free.expect("free space");
                (ChronosTarget::FreeSpace { disk: d.path.clone(), token: confirm_token(&d), start: f.start, size: bytes.min(f.size) }, d.model.clone())
            } else {
                (ChronosTarget::ShrinkSystem { size: bytes }, tr("This Computer’s Disk").to_string())
            };
            host.nav.push(&protect_page(&host, target, name, None, Protect::New, on_done.clone()));
        });
    }
    (host.page)("chronos-size", tr("Backup Partition"), content.upcast_ref(), Some(next.upcast_ref()))
}

#[derive(Clone, Copy, PartialEq)]
enum Protect {
    /// A new Chronos disk: an optional password.
    New,
    /// An existing one with a password: type it.
    Existing,
    /// An existing one without a password.
    None,
}

fn system_encrypted() -> bool {
    std::fs::read_to_string("/proc/self/mountinfo")
        .unwrap_or_default()
        .lines()
        .find(|l| l.split(' ').nth(4) == Some("/"))
        .is_some_and(|l| l.contains("/dev/mapper/") || l.contains(" /dev/dm-"))
}

fn protect_page(host: &H, target: ChronosTarget, name: String, erase_warning: Option<String>, mode: Protect, on_done: Rc<dyn Fn()>) -> adw::NavigationPage {
    let content = vbox(18);
    content.append(&heading("channel-secure-symbolic", tr("Almost Done"), &trf("Backups go to “{disk}”.", &[("disk", &name)])));
    let rows = list();
    let freq_model = gtk::StringList::new(&Frequency::ALL.iter().map(|f| tr_freq(*f)).collect::<Vec<_>>());
    let freq = adw::ComboRow::builder().title(tr("Back Up Automatically")).model(&freq_model).build();
    rows.append(&freq);
    let protect = adw::SwitchRow::builder().title(tr("Protect Backups With a Password")).subtitle(tr("Then nobody can read your backups without it, even with the disk in their hands")).build();
    let pw = adw::PasswordEntryRow::builder().title(tr("Password")).build();
    let pw2 = adw::PasswordEntryRow::builder().title(tr("Password Again")).build();
    match mode {
        Protect::New => {
            protect.set_active(system_encrypted());
            rows.append(&protect);
            rows.append(&pw);
            rows.append(&pw2);
            let sync = {
                let (protect, pw, pw2) = (protect.clone(), pw.clone(), pw2.clone());
                move || {
                    pw.set_visible(protect.is_active());
                    pw2.set_visible(protect.is_active());
                }
            };
            sync();
            protect.connect_active_notify(move |_| sync());
        }
        Protect::Existing => {
            pw.set_title(tr("Password of the Backup Disk"));
            rows.append(&pw);
        }
        Protect::None => {}
    }
    content.append(&rows);
    if mode == Protect::New {
        content.append(&label(tr("Write the password down and keep it safe. Without it, the backups cannot be opened, not even by MAN."), &["dim-label"]));
    }
    let go = pill(if erase_warning.is_some() { tr("_Erase and Use for Backups") } else { tr("_Use for Backups") }, Some(if erase_warning.is_some() { "destructive-action" } else { "suggested-action" }));
    {
        let host2 = host.clone();
        go.connect_clicked(move |_| {
            let password = match mode {
                Protect::New if protect.is_active() => {
                    if pw.text().is_empty() {
                        (host2.toast)(tr("Type a password, or turn the password off."));
                        return;
                    }
                    if pw.text() != pw2.text() {
                        (host2.toast)(tr("The passwords are not the same."));
                        return;
                    }
                    Some(pw.text().to_string())
                }
                Protect::Existing => {
                    if pw.text().is_empty() {
                        (host2.toast)(tr("Type the password of the backup disk."));
                        return;
                    }
                    Some(pw.text().to_string())
                }
                _ => None,
            };
            let frequency = Frequency::ALL[freq.selected() as usize % Frequency::ALL.len()];
            let start = {
                let (host, target, on_done) = (host2.clone(), target.clone(), on_done.clone());
                Rc::new(move || run_setup(&host, target.clone(), password.clone(), frequency, on_done.clone()))
            };
            match &erase_warning {
                Some(w) => {
                    let d = adw::AlertDialog::new(Some(&trf("Erase “{disk}”?", &[("disk", &name)])), Some(w));
                    d.add_response("cancel", tr("_Cancel"));
                    d.add_response("erase", tr("_Erase"));
                    d.set_response_appearance("erase", adw::ResponseAppearance::Destructive);
                    d.set_default_response(Some("cancel"));
                    d.connect_response(None, move |_, r| {
                        if r == "erase" {
                            start();
                        }
                    });
                    d.present(Some(&host2.window));
                }
                None => start(),
            }
        });
    }
    (host.page)("chronos-protect", tr("Backup Settings"), content.upcast_ref(), Some(go.upcast_ref()))
}

pub fn tr_freq(f: Frequency) -> &'static str {
    match f {
        Frequency::Hourly => tr("Every Hour"),
        Frequency::Daily => tr("Every Day"),
        Frequency::Weekly => tr("Every Week"),
        Frequency::Manual => tr("Only When I Ask"),
    }
}

fn run_setup(host: &H, target: ChronosTarget, password: Option<String>, frequency: Frequency, on_done: Rc<dyn Fn()>) {
    if host.busy.get() {
        return;
    }
    host.busy.set(true);
    let (page, _set) = working_page(host, "com.man.ChronosDrive", tr("Preparing the Backup Disk"), tr("This takes a moment."));
    host.nav.push(&page);
    let host = host.clone();
    glib::spawn_future_local(async move {
        let r = backend::call(&Request::ChronosSetup { target, password, frequency }, |_| {}).await;
        host.busy.set(false);
        match r {
            Ok(_) => on_done(),
            Err(f) => {
                drop_top(&host.nav);
                fail_dialog(&host, tr("The Backup Disk Could Not Be Prepared"), &f);
            }
        }
    });
}

// ─────────────────────────── Restore ───────────────────────────

/// Bring a whole backup back. `admin`: MAN Recovery's administrator and password.
/// `on_done` gets the result once the restore finished or failed.
pub fn restore_start(host: &H, admin: Option<(String, String)>, on_done: Rc<dyn Fn(Result<String, backend::Failure>)>) {
    load_css();
    let wait = waiting_page(host, tr("Restore From Chronos"), tr("Looking for backup disks…"));
    if host.nav.visible_page().is_none() {
        host.nav.add(&wait);
    } else {
        host.nav.push(&wait);
    }
    restore_probe(host, admin, on_done);
}

fn restore_probe(host: &H, admin: Option<(String, String)>, on_done: Rc<dyn Fn(Result<String, backend::Failure>)>) {
    let host = host.clone();
    glib::spawn_future_local(async move {
        match probe().await {
            Ok(p) => replace_top(&host.nav, &restore_disk_page(&host, p.existing, admin, on_done)),
            Err(f) => {
                drop_top(&host.nav);
                fail_dialog(&host, tr("Disks Could Not Be Read"), &f);
            }
        }
    });
}

fn restore_disk_page(host: &H, disks: Vec<ChronosDiskFound>, admin: Option<(String, String)>, on_done: Rc<dyn Fn(Result<String, backend::Failure>)>) -> adw::NavigationPage {
    let content = vbox(18);
    content.append(&heading("com.man.Chronos", tr("Restore From Chronos"), tr("Connect the disk with your backups and choose it.")));
    if disks.is_empty() {
        content.append(&label(tr("No backup disk was found. Connect it, wait a few seconds, then look again."), &["dim-label"]));
    } else {
        let rows = list();
        for d in disks {
            let sub = format!("{} · {}", if d.internal { tr("Inside this computer") } else { tr("External disk") }, human_size(d.size));
            let row = choice_row("com.man.ChronosDrive", &d.name, &sub);
            let (host, admin, on_done) = (host.clone(), admin.clone(), on_done.clone());
            row.connect_activated(move |_| {
                if d.encrypted {
                    host.nav.push(&restore_password_page(&host, d.clone(), admin.clone(), on_done.clone()));
                } else {
                    list_backups(&host, d.clone(), None, admin.clone(), on_done.clone());
                }
            });
            rows.append(&row);
        }
        content.append(&rows);
    }
    let again = pill(tr("_Look Again"), None);
    {
        let (host, admin, on_done) = (host.clone(), admin.clone(), on_done.clone());
        again.connect_clicked(move |_| {
            replace_top(&host.nav, &waiting_page(&host, tr("Restore From Chronos"), tr("Looking for backup disks…")));
            restore_probe(&host, admin.clone(), on_done.clone());
        });
    }
    content.append(&again);
    (host.page)("chronos-restore-disk", tr("Restore From Chronos"), content.upcast_ref(), None)
}

fn restore_password_page(host: &H, d: ChronosDiskFound, admin: Option<(String, String)>, on_done: Rc<dyn Fn(Result<String, backend::Failure>)>) -> adw::NavigationPage {
    let content = vbox(18);
    content.append(&heading("channel-secure-symbolic", tr("This Backup Disk Has a Password"), tr("Type the password chosen when the backups were set up.")));
    let rows = list();
    let pw = adw::PasswordEntryRow::builder().title(tr("Password")).activates_default(true).build();
    rows.append(&pw);
    content.append(&rows);
    let next = pill(tr("_Continue"), Some("suggested-action"));
    let go = {
        let (host, pw) = (host.clone(), pw.clone());
        Rc::new(move || {
            if pw.text().is_empty() {
                return;
            }
            list_backups(&host, d.clone(), Some(pw.text().to_string()), admin.clone(), on_done.clone());
        })
    };
    {
        let go = go.clone();
        next.connect_clicked(move |_| go());
    }
    pw.connect_entry_activated(move |_| go());
    let page = (host.page)("chronos-restore-password", tr("Password"), content.upcast_ref(), Some(next.upcast_ref()));
    page.connect_shown(move |_| {
        pw.grab_focus();
    });
    page
}

fn list_backups(host: &H, d: ChronosDiskFound, password: Option<String>, admin: Option<(String, String)>, on_done: Rc<dyn Fn(Result<String, backend::Failure>)>) {
    if host.busy.get() {
        return;
    }
    host.busy.set(true);
    host.nav.push(&waiting_page(host, tr("Restore From Chronos"), tr("Reading the backups…")));
    let host = host.clone();
    glib::spawn_future_local(async move {
        let mut found = vec![];
        let r = backend::call(&Request::ChronosList { device: d.device.clone(), password: password.clone() }, |ev| {
            if let Event::ChronosBackups { backups } = ev {
                found = backups.clone();
            }
        })
        .await;
        host.busy.set(false);
        match r {
            Ok(_) => replace_top(&host.nav, &backups_page(&host, d, password, found, admin, on_done)),
            Err(f) => {
                drop_top(&host.nav);
                (host.toast)(&f.message);
            }
        }
    });
}

fn backups_page(host: &H, d: ChronosDiskFound, password: Option<String>, backups: Vec<ChronosBackup>, admin: Option<(String, String)>, on_done: Rc<dyn Fn(Result<String, backend::Failure>)>) -> adw::NavigationPage {
    let content = vbox(18);
    content.append(&heading("com.man.Chronos", tr("Choose a Backup"), tr("Everything on this computer becomes what it was at that moment: apps, settings, accounts and files.")));
    if backups.is_empty() {
        content.append(&label(tr("There are no backups on this disk yet."), &["dim-label"]));
    }
    // One group per computer, newest first.
    let mut machines: Vec<String> = vec![];
    for b in &backups {
        if !machines.contains(&b.machine_id) {
            machines.push(b.machine_id.clone());
        }
    }
    let this_arch = SYSTEM_ARCH;
    for m in machines {
        let of: Vec<&ChronosBackup> = backups.iter().filter(|b| b.machine_id == m).collect();
        let group = adw::PreferencesGroup::builder().title(glib::markup_escape_text(&of[0].hostname)).build();
        let users: Vec<String> = of[0].users.iter().map(|(_, real)| real.clone()).collect();
        if !users.is_empty() {
            group.set_description(Some(&trf("Accounts: {names}", &[("names", &users.join(", "))])));
        }
        for b in of {
            let row = adw::ActionRow::builder().title(date_text(&b.created)).subtitle(format!("MAN {}", b.version)).activatable(true).build();
            row.add_prefix(&icon("document-open-recent-symbolic"));
            row.add_suffix(&icon("go-next-symbolic"));
            if b.arch != this_arch {
                row.set_sensitive(false);
                row.set_subtitle(tr("From a different kind of computer"));
            }
            let (host, b, d, password, admin, on_done) = (host.clone(), b.clone(), d.clone(), password.clone(), admin.clone(), on_done.clone());
            row.connect_activated(move |_| confirm_restore(&host, &d, password.clone(), &b, admin.clone(), on_done.clone()));
            group.add(&row);
        }
        content.append(&group);
    }
    (host.page)("chronos-restore-list", tr("Choose a Backup"), content.upcast_ref(), None)
}

fn confirm_restore(host: &H, d: &ChronosDiskFound, password: Option<String>, b: &ChronosBackup, admin: Option<(String, String)>, on_done: Rc<dyn Fn(Result<String, backend::Failure>)>) {
    let body = trf(
        "This computer becomes exactly what “{name}” was at {date}. Apps, settings, accounts and files from after that are replaced. When it is done, restart the computer.",
        &[("name", &b.hostname), ("date", &date_full(&b.created))],
    );
    let dialog = adw::AlertDialog::new(Some(tr("Restore This Backup?")), Some(&body));
    dialog.add_response("cancel", tr("_Cancel"));
    dialog.add_response("restore", tr("_Restore"));
    dialog.set_response_appearance("restore", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    let (host2, device, b) = (host.clone(), d.device.clone(), b.clone());
    dialog.connect_response(None, move |_, r| {
        if r != "restore" || host2.busy.get() {
            return;
        }
        host2.busy.set(true);
        let (page, set) = working_page(&host2, "com.man.Chronos", tr("Restoring Your Backup"), tr("Do not turn the computer off or disconnect the backup disk."));
        host2.nav.push(&page);
        let (host, device, b, password, admin, on_done) = (host2.clone(), device.clone(), b.clone(), password.clone(), admin.clone(), on_done.clone());
        glib::spawn_future_local(async move {
            let req = Request::ChronosRestore { device, password, machine_id: b.machine_id.clone(), id: b.id.clone(), admin };
            let r = backend::call(&req, |ev| {
                if let Event::Progress { fraction, detail } = ev {
                    set(*fraction, detail);
                }
            })
            .await;
            host.busy.set(false);
            on_done(r);
        });
    });
    dialog.present(Some(&host.window));
}
