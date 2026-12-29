//! MAN Disks: see the disks of the computer, what is on them and how full
//! they are; erase them, make and delete partitions, check them (First Aid),
//! mount and eject. Laid out like a classic disk utility: drives and their
//! partitions on the left, a picture of the selected one on the right.
//!
//! Everything is read with lsblk as the user; changes go through the system
//! helper (administrator), mounting and ejecting through udisks.
use crate::backend;
use crate::i18n::{tr, trf};
use crate::ui::*;
use adw::prelude::*;
use gtk::{gio, glib};
use man_common::*;
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const COLS: &str = "NAME,PATH,TYPE,SIZE,MODEL,SERIAL,TRAN,RM,RO,FSTYPE,FSVER,LABEL,PARTLABEL,UUID,PARTTYPE,PARTTYPENAME,MOUNTPOINTS,FSUSED,FSAVAIL,FSSIZE,PTTYPE,VENDOR,HOTPLUG";
const MIB: u64 = 1 << 20;
const GIB: u64 = 1 << 30;

const CSS: &str = r#"
.disks-sidebar row { padding: 4px 6px; }
.disks-section { font-weight: 700; font-size: 0.85em; opacity: 0.6; padding: 10px 8px 4px 8px; }
.disks-name { font-weight: 800; font-size: 1.9em; }
.disks-capacity { border: 1px solid alpha(currentColor, 0.25); border-radius: 10px; padding: 6px 18px; }
.disks-capacity .size { font-size: 1.6em; font-weight: 300; }
.disks-capacity-caption { font-size: 0.75em; font-weight: 700; opacity: 0.6; letter-spacing: 1px; }
.disks-dot { border-radius: 99px; min-width: 12px; min-height: 12px; }
.disks-legend-name { font-weight: 700; }
.disks-info { border-radius: 12px; }
.disks-info .key { opacity: 0.75; }
.disks-toolbar button { padding: 4px 8px; }
"#;

// ─────────────────────────── The model ───────────────────────────

#[derive(Clone, Debug, Default)]
struct Part {
    path: String,
    number: u32,
    start: u64,
    size: u64,
    fstype: String,
    fsver: String,
    label: String,
    partlabel: String,
    uuid: String,
    parttype: String,
    parttypename: String,
    mountpoints: Vec<String>,
    used: Option<u64>,
    avail: Option<u64>,
    /// Inside LUKS: the unlocked filesystem's type (when unlocked).
    inner_fs: String,
    unlocked: bool,
}

#[derive(Clone, Debug, Default)]
struct Drive {
    path: String,
    model: String,
    serial: String,
    size: u64,
    transport: String,
    removable: bool,
    read_only: bool,
    table: String,
    parts: Vec<Part>,
    /// Unpartitioned regions (start, size), at least 1 GiB.
    free: Vec<(u64, u64)>,
}

impl Drive {
    fn external(&self) -> bool {
        self.removable || self.transport == "usb"
    }
    fn token(&self) -> String {
        format!("{}|{}|{}", self.path, self.size, self.serial)
    }
    fn icon(&self) -> &'static str {
        if self.parts.iter().any(|p| p.parttype == CHRONOS_PARTTYPE) {
            "com.man.ChronosDrive"
        } else if self.external() {
            "drive-removable-media"
        } else {
            "drive-harddisk"
        }
    }
    fn running_man(&self) -> bool {
        self.parts.iter().any(|p| p.mountpoints.iter().any(|m| m == "/" || m == "/run/live/medium"))
    }
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).map(|x| x.trim().to_string()).unwrap_or_default()
}
fn n(v: &Value, k: &str) -> Option<u64> {
    match v.get(k) {
        Some(Value::Number(x)) => x.as_u64(),
        Some(Value::String(x)) => x.parse().ok(),
        _ => None,
    }
}
fn b(v: &Value, k: &str) -> bool {
    matches!(v.get(k), Some(Value::Bool(true))) || matches!(v.get(k), Some(Value::String(x)) if x == "1")
}
fn mps(v: &Value) -> Vec<String> {
    v.get("mountpoints").and_then(|m| m.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}
fn sysfs(path: &str, what: &str) -> Option<u64> {
    let name = path.rsplit('/').next()?;
    std::fs::read_to_string(format!("/sys/class/block/{name}/{what}")).ok()?.trim().parse().ok()
}

fn read_drives() -> (Vec<Drive>, String) {
    let out = std::process::Command::new("lsblk").args(["-J", "-b", "-o", COLS]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let json: Value = serde_json::from_str(&out).unwrap_or(Value::Null);
    let mut drives = vec![];
    for d in json["blockdevices"].as_array().cloned().unwrap_or_default() {
        let path = s(&d, "path");
        if s(&d, "type") != "disk" || path.starts_with("/dev/zram") || path.starts_with("/dev/loop") || path.starts_with("/dev/sr") || n(&d, "size").unwrap_or(0) == 0 {
            continue;
        }
        let mut parts = vec![];
        for p in d.get("children").and_then(|c| c.as_array()).cloned().unwrap_or_default() {
            if s(&p, "type") != "part" {
                continue;
            }
            let ppath = s(&p, "path");
            let mut part = Part {
                number: sysfs(&ppath, "partition").unwrap_or(0) as u32,
                start: sysfs(&ppath, "start").unwrap_or(0) * 512,
                size: n(&p, "size").unwrap_or(0),
                fstype: s(&p, "fstype"),
                fsver: s(&p, "fsver"),
                label: s(&p, "label"),
                partlabel: s(&p, "partlabel"),
                uuid: s(&p, "uuid"),
                parttype: s(&p, "parttype").to_lowercase(),
                parttypename: s(&p, "parttypename"),
                mountpoints: mps(&p),
                used: n(&p, "fsused"),
                avail: n(&p, "fsavail"),
                path: ppath,
                ..Default::default()
            };
            // Unlocked encrypted partition: the filesystem inside it.
            if let Some(c) = p.get("children").and_then(|c| c.as_array()).and_then(|c| c.first()) {
                part.unlocked = true;
                part.inner_fs = s(c, "fstype");
                part.mountpoints.extend(mps(c));
                part.used = part.used.or(n(c, "fsused"));
                part.avail = part.avail.or(n(c, "fsavail"));
                if part.label.is_empty() {
                    part.label = s(c, "label");
                }
            }
            parts.push(part);
        }
        parts.sort_by_key(|p| p.start);
        let size = n(&d, "size").unwrap_or(0);
        // Gaps between partitions (GPT keeps the first and last MiB).
        let mut free = vec![];
        let mut at = MIB;
        for p in &parts {
            if p.start > at && p.start - at >= GIB {
                free.push((at, (p.start - at) / MIB * MIB));
            }
            at = at.max((p.start + p.size).div_ceil(MIB) * MIB);
        }
        let end = size.saturating_sub(MIB);
        if end > at && end - at >= GIB && !s(&d, "pttype").is_empty() {
            free.push((at, (end - at) / MIB * MIB));
        }
        let model = {
            let m = s(&d, "model");
            if !m.is_empty() {
                m
            } else {
                match s(&d, "tran").as_str() {
                    "nvme" => tr("NVMe Drive").to_string(),
                    "usb" => tr("USB Drive").to_string(),
                    _ if path.starts_with("/dev/vd") => tr("Virtual Disk").to_string(),
                    _ if path.starts_with("/dev/mmcblk") => tr("Memory Card").to_string(),
                    _ => tr("Disk").to_string(),
                }
            }
        };
        drives.push(Drive {
            model,
            serial: s(&d, "serial"),
            size,
            transport: s(&d, "tran"),
            removable: b(&d, "rm") || b(&d, "hotplug"),
            read_only: b(&d, "ro"),
            table: s(&d, "pttype"),
            parts,
            free,
            path,
        });
    }
    (drives, out)
}

/// What people would call a partition.
fn part_name(p: &Part) -> String {
    if p.parttype == CHRONOS_PARTTYPE {
        return CHRONOS_NAME.into();
    }
    match p.label.as_str() {
        "MAN" | "MAN_CRYPT" => return tr("MAN").to_string(),
        "MAN_BOOT" => return tr("MAN Start-up").to_string(),
        "MAN_EFI" => return tr("EFI System").to_string(),
        "MAN_LIVE" => return tr("MAN Installer").to_string(),
        "" => {}
        l => return l.to_string(),
    }
    if p.parttype == ESP_GUID {
        return tr("EFI System").to_string();
    }
    if p.parttype == MSR_GUID {
        return tr("Microsoft Reserved").to_string();
    }
    if p.fstype == "apfs" || p.parttypename.contains("APFS") {
        return tr("macOS").to_string();
    }
    if !p.partlabel.is_empty() {
        return p.partlabel.clone();
    }
    trf("Partition {n}", &[("n", &p.number)])
}

fn kind_text(p: &Part) -> String {
    if p.parttype == CHRONOS_PARTTYPE {
        return if p.fstype == "crypto_LUKS" { tr("Backups for Chronos · password protected").to_string() } else { tr("Backups for Chronos").to_string() };
    }
    let fs = match (p.fstype.as_str(), p.inner_fs.as_str()) {
        ("crypto_LUKS", "") => tr("Encrypted (locked)").to_string(),
        ("crypto_LUKS", inner) => trf("Encrypted · {fs}", &[("fs", &fs_name(inner))]),
        ("", _) => tr("Unknown or empty").to_string(),
        (f, _) => fs_name(f),
    };
    fs
}

fn fs_name(f: &str) -> String {
    match f {
        "vfat" => "FAT".into(),
        "exfat" => "exFAT".into(),
        "ntfs" => "NTFS".into(),
        "ext4" => "Ext4".into(),
        "btrfs" => "Btrfs".into(),
        "swap" => tr("Swap").to_string(),
        "apfs" => "APFS".into(),
        "hfsplus" => "Mac OS Extended".into(),
        "iso9660" => tr("Disc image").to_string(),
        o => o.to_string(),
    }
}

fn part_icon(p: &Part, drive: &Drive) -> &'static str {
    if p.parttype == CHRONOS_PARTTYPE {
        "com.man.ChronosDrive-symbolic"
    } else if p.fstype == "crypto_LUKS" {
        "channel-secure-symbolic"
    } else if drive.external() {
        "drive-removable-media-symbolic"
    } else {
        "drive-harddisk-symbolic"
    }
}

/// Adwaita palette for the parts of the bar.
const COLORS: &[(f64, f64, f64)] = &[
    (0.208, 0.518, 0.894), // blue
    (0.902, 0.380, 0.000), // orange
    (0.149, 0.635, 0.412), // green
    (0.965, 0.827, 0.176), // yellow
    (0.596, 0.416, 0.267), // brown
    (0.878, 0.106, 0.141), // red
    (0.133, 0.627, 0.796), // teal
];
const CHRONOS_COLOR: (f64, f64, f64) = (0.569, 0.255, 0.675);
const MAN_COLOR: (f64, f64, f64) = (0.180, 0.761, 0.494);

fn part_color(p: &Part, i: usize) -> (f64, f64, f64) {
    if p.parttype == CHRONOS_PARTTYPE {
        CHRONOS_COLOR
    } else if p.label == "MAN" || p.label == "MAN_CRYPT" {
        MAN_COLOR
    } else {
        COLORS[i % COLORS.len()]
    }
}

// ─────────────────────────── The window ───────────────────────────

#[derive(Clone, PartialEq)]
enum Sel {
    Drive(String),
    Part(String, String),
}

struct Ctx {
    window: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    sidebar: gtk::ListBox,
    content: gtk::Box,
    split: adw::NavigationSplitView,
    drives: RefCell<Vec<Drive>>,
    raw: RefCell<String>,
    sel: RefCell<Option<Sel>>,
    rows: RefCell<Vec<(gtk::ListBoxRow, Sel)>>,
    filling: Cell<bool>,
    busy: Cell<bool>,
    // Toolbar
    aid: gtk::Button,
    partition: gtk::Button,
    erase: gtk::Button,
    mount: gtk::Button,
    mount_content: adw::ButtonContent,
    info: gtk::Button,
    add: gtk::Button,
    remove: gtk::Button,
}

type C = Rc<Ctx>;

impl Ctx {
    fn toast(&self, t: &str) {
        self.toasts.add_toast(adw::Toast::new(t));
    }

    fn selected(&self) -> Option<(Drive, Option<Part>)> {
        let sel = self.sel.borrow().clone()?;
        let drives = self.drives.borrow();
        match sel {
            Sel::Drive(d) => drives.iter().find(|x| x.path == d).map(|d| (d.clone(), None)),
            Sel::Part(d, p) => {
                let d = drives.iter().find(|x| x.path == d)?;
                let part = d.parts.iter().find(|x| x.path == p)?.clone();
                Some((d.clone(), Some(part)))
            }
        }
    }

    fn reload(self: &Rc<Self>, force: bool) {
        let (drives, raw) = read_drives();
        if !force && *self.raw.borrow() == raw {
            return;
        }
        *self.raw.borrow_mut() = raw;
        *self.drives.borrow_mut() = drives;
        self.fill_sidebar();
    }

    fn fill_sidebar(self: &Rc<Self>) {
        self.filling.set(true);
        while let Some(c) = self.sidebar.first_child() {
            self.sidebar.remove(&c);
        }
        self.rows.borrow_mut().clear();
        let drives = self.drives.borrow().clone();
        for (title, external) in [(tr("Internal"), false), (tr("External"), true)] {
            let group: Vec<&Drive> = drives.iter().filter(|d| d.external() == external).collect();
            if group.is_empty() {
                continue;
            }
            let head = gtk::Label::builder().label(title).xalign(0.0).build();
            head.add_css_class("disks-section");
            let hrow = gtk::ListBoxRow::builder().child(&head).selectable(false).activatable(false).build();
            self.sidebar.append(&hrow);
            for d in group {
                let r = side_row(&format!("{}-symbolic", d.icon()), &d.model, &human_size(d.size), 0);
                self.sidebar.append(&r);
                self.rows.borrow_mut().push((r, Sel::Drive(d.path.clone())));
                for p in &d.parts {
                    let r = side_row(part_icon(p, d), &part_name(p), &human_size(p.size), 1);
                    self.sidebar.append(&r);
                    self.rows.borrow_mut().push((r, Sel::Part(d.path.clone(), p.path.clone())));
                }
            }
        }
        // Keep the selection; else the disk MAN runs from, else the first one.
        let want = self.sel.borrow().clone();
        let rows = self.rows.borrow().clone();
        let pick = rows
            .iter()
            .find(|(_, s)| Some(s) == want.as_ref())
            .or_else(|| rows.iter().find(|(_, s)| matches!(s, Sel::Drive(p) if drives.iter().any(|d| &d.path == p && d.running_man()))))
            .or_else(|| rows.first())
            .cloned();
        self.filling.set(false);
        match pick {
            Some((row, sel)) => {
                *self.sel.borrow_mut() = Some(sel);
                self.sidebar.select_row(Some(&row));
            }
            None => *self.sel.borrow_mut() = None,
        }
        self.show();
    }

    fn show(self: &Rc<Self>) {
        while let Some(c) = self.content.first_child() {
            self.content.remove(&c);
        }
        let Some((drive, part)) = self.selected() else {
            self.content.append(&adw::StatusPage::builder().icon_name("drive-harddisk-symbolic").title(tr("No Disks")).vexpand(true).build());
            for b in [&self.aid, &self.partition, &self.erase, &self.mount, &self.info, &self.add, &self.remove] {
                b.set_sensitive(false);
            }
            return;
        };
        self.content.append(&match &part {
            None => drive_view(&drive),
            Some(p) => part_view(&drive, p),
        });
        // What the buttons can do for this selection.
        let changeable = !drive.read_only && !(drive.running_man() && part.is_none());
        let system_part = part.as_ref().is_some_and(|p| {
            p.mountpoints.iter().any(|m| ["/", "/home", "/boot", "/boot/efi", "/.snapshots", "[SWAP]", "/run/live/medium"].contains(&m.as_str()))
                || ["MAN", "MAN_CRYPT", "MAN_BOOT", "MAN_EFI"].contains(&p.label.as_str())
                || p.parttype == ESP_GUID
        });
        self.aid.set_sensitive(part.as_ref().is_some_and(|p| !p.fstype.is_empty() && p.fstype != "swap" && p.parttype != CHRONOS_PARTTYPE));
        self.erase.set_sensitive(changeable && !system_part && part.as_ref().map_or(true, |p| p.parttype != CHRONOS_PARTTYPE));
        self.partition.set_sensitive(!drive.read_only && !drive.free.is_empty() && !drive.table.is_empty());
        self.add.set_sensitive(self.partition.is_sensitive());
        self.remove.set_sensitive(part.is_some() && !system_part && !drive.read_only);
        self.info.set_sensitive(true);
        // Mount / Unmount / Eject.
        let (label, icon_name, enabled) = match &part {
            Some(p) if !p.mountpoints.is_empty() => (tr("Unmount"), "media-eject-symbolic", !system_part),
            Some(p) if p.fstype == "crypto_LUKS" && !p.unlocked => (tr("Unlock"), "channel-insecure-symbolic", p.parttype != CHRONOS_PARTTYPE),
            Some(p) => (tr("Mount"), "folder-symbolic", !p.fstype.is_empty() && p.fstype != "swap" && p.parttype != CHRONOS_PARTTYPE),
            None => (tr("Eject"), "media-eject-symbolic", drive.external() && !drive.running_man()),
        };
        self.mount_content.set_label(label);
        self.mount_content.set_icon_name(icon_name);
        self.mount.set_sensitive(enabled);
    }
}

fn side_row(icon_name: &str, title: &str, size: &str, level: i32) -> gtk::ListBoxRow {
    let b = gtk::Box::builder().spacing(8).margin_start(4 + level * 20).build();
    let img = gtk::Image::from_icon_name(icon_name);
    b.append(&img);
    let t = gtk::Label::builder().label(title).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build();
    if level == 0 {
        t.add_css_class("heading");
    }
    b.append(&t);
    let sz = gtk::Label::builder().label(size).build();
    sz.add_css_class("dim-label");
    sz.add_css_class("caption");
    b.append(&sz);
    gtk::ListBoxRow::builder().child(&b).build()
}

// ─────────────────────────── Detail views ───────────────────────────

fn header_view(icon_name: &str, title: &str, subtitle: &str, size: u64, caption: &str) -> gtk::Box {
    let b = gtk::Box::builder().spacing(18).build();
    let img = gtk::Image::from_icon_name(icon_name);
    img.set_pixel_size(96);
    b.append(&img);
    let texts = gtk::Box::builder().orientation(gtk::Orientation::Vertical).valign(gtk::Align::Center).hexpand(true).spacing(2).build();
    let t = gtk::Label::builder().label(title).xalign(0.0).wrap(true).build();
    t.add_css_class("disks-name");
    let st = gtk::Label::builder().label(subtitle).xalign(0.0).wrap(true).build();
    st.add_css_class("dim-label");
    texts.append(&t);
    texts.append(&st);
    b.append(&texts);
    let cap = gtk::Box::builder().orientation(gtk::Orientation::Vertical).valign(gtk::Align::Center).spacing(6).build();
    let frame = gtk::Box::builder().halign(gtk::Align::Center).build();
    frame.add_css_class("disks-capacity");
    let sl = gtk::Label::new(Some(&human_size(size)));
    sl.add_css_class("size");
    frame.append(&sl);
    cap.append(&frame);
    let c = gtk::Label::new(Some(&caption.to_uppercase()));
    c.add_css_class("disks-capacity-caption");
    cap.append(&c);
    b.append(&cap);
    b
}

/// A rounded bar made of coloured parts; `None` colour = free (empty).
fn bar_view(segments: Vec<(u64, Option<(f64, f64, f64)>)>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder().content_height(36).hexpand(true).margin_top(12).build();
    area.set_draw_func(move |w, cr, width, height| {
        let (wf, hf) = (width as f64, height as f64);
        let total: u64 = segments.iter().map(|s| s.0).sum::<u64>().max(1);
        let r = 8.0;
        let rounded = |cr: &gtk::cairo::Context| {
            cr.new_sub_path();
            cr.arc(wf - r, r, r, -std::f64::consts::FRAC_PI_2, 0.0);
            cr.arc(wf - r, hf - r, r, 0.0, std::f64::consts::FRAC_PI_2);
            cr.arc(r, hf - r, r, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
            cr.arc(r, r, r, std::f64::consts::PI, 1.5 * std::f64::consts::PI);
            cr.close_path();
        };
        let fg = w.color();
        rounded(cr);
        cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, 0.08);
        let _ = cr.fill_preserve();
        cr.save().ok();
        cr.clip();
        let mut x = 0.0;
        for (size, color) in &segments {
            let sw = (*size as f64 / total as f64) * wf;
            if let Some((r, g, b)) = color {
                cr.set_source_rgb(*r, *g, *b);
                cr.rectangle(x, 0.0, sw.max(2.0), hf);
                let _ = cr.fill();
                // A thin gap between parts.
                cr.set_source_rgba(0.0, 0.0, 0.0, 0.15);
                cr.rectangle(x + sw - 1.0, 0.0, 1.0, hf);
                let _ = cr.fill();
            }
            x += sw;
        }
        cr.restore().ok();
        rounded(cr);
        cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, 0.2);
        cr.set_line_width(1.0);
        let _ = cr.stroke();
    });
    area
}

fn legend_view(items: &[(String, u64, Option<(f64, f64, f64)>)]) -> gtk::FlowBox {
    let flow = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).min_children_per_line(2).max_children_per_line(5).column_spacing(24).row_spacing(12).homogeneous(true).build();
    for (name, size, color) in items {
        let b = gtk::Box::builder().spacing(8).build();
        let dot = gtk::DrawingArea::builder().content_width(12).content_height(12).valign(gtk::Align::Start).margin_top(3).build();
        let color = *color;
        dot.set_draw_func(move |w, cr, wd, ht| {
            cr.arc(wd as f64 / 2.0, ht as f64 / 2.0, 6.0, 0.0, 2.0 * std::f64::consts::PI);
            match color {
                Some((r, g, b)) => cr.set_source_rgb(r, g, b),
                None => {
                    let fg = w.color();
                    cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, 0.25);
                }
            }
            let _ = cr.fill();
        });
        b.append(&dot);
        let t = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).build();
        let nl = gtk::Label::builder().label(name).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
        nl.add_css_class("disks-legend-name");
        let sl = gtk::Label::builder().label(human_size(*size)).xalign(0.0).build();
        sl.add_css_class("dim-label");
        t.append(&nl);
        t.append(&sl);
        b.append(&t);
        flow.append(&b);
    }
    flow
}

/// Two columns of "key: value" lines in a card.
fn info_view(pairs: &[(&str, String)]) -> gtk::Box {
    let card = gtk::Box::builder().spacing(0).margin_top(6).build();
    card.add_css_class("card");
    card.add_css_class("disks-info");
    let half = pairs.len().div_ceil(2);
    for (ci, chunk) in [&pairs[..half], &pairs[half..]].into_iter().enumerate() {
        let col = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).hexpand(true).build();
        col.add_css_class("background");
        col.set_css_classes(&["disks-info-col"]);
        for (k, v) in chunk {
            let r = gtk::Box::builder().spacing(12).margin_top(10).margin_bottom(10).margin_start(16).margin_end(16).build();
            let kl = gtk::Label::builder().label(format!("{k}:")).xalign(0.0).build();
            kl.add_css_class("key");
            let vl = gtk::Label::builder().label(v).xalign(1.0).hexpand(true).selectable(true).ellipsize(gtk::pango::EllipsizeMode::Middle).build();
            r.append(&kl);
            r.append(&vl);
            col.append(&r);
        }
        if ci == 1 {
            card.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        }
        card.append(&col);
    }
    card
}

fn view_box() -> gtk::Box {
    gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(18).margin_top(24).margin_bottom(24).margin_start(24).margin_end(24).build()
}

fn connection(d: &Drive) -> String {
    match d.transport.as_str() {
        "nvme" => "PCI-Express (NVMe)".into(),
        "sata" | "ata" => "SATA".into(),
        "usb" => "USB".into(),
        "mmc" => tr("Memory card").to_string(),
        "virtio" | "" if d.path.starts_with("/dev/vd") => tr("Virtual").to_string(),
        "" => "—".into(),
        o => o.to_uppercase(),
    }
}

fn table_name(t: &str) -> String {
    match t {
        "gpt" => "GUID (GPT)".into(),
        "dos" => "Master Boot Record (MBR)".into(),
        "" => tr("None").to_string(),
        o => o.to_string(),
    }
}

fn drive_view(d: &Drive) -> gtk::Widget {
    let v = view_box();
    let sub = format!("{} · {}", if d.external() { tr("External disk") } else { tr("Inside this computer") }, table_name(&d.table));
    let caption = trf("Shared by {n} partitions", &[("n", &d.parts.len())]);
    v.append(&header_view(d.icon(), &d.model, &sub, d.size, if d.parts.len() == 1 { tr("One partition") } else { &caption }));
    v.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    // The disk from start to end: partitions and free space, in order.
    let mut segs = vec![];
    let mut legend = vec![];
    let mut at = 0u64;
    let mut free_total = 0u64;
    for (i, p) in d.parts.iter().enumerate() {
        if p.start > at && p.start - at >= MIB * 8 {
            segs.push((p.start - at, None));
        }
        let c = part_color(p, i);
        segs.push((p.size, Some(c)));
        legend.push((part_name(p), p.size, Some(c)));
        at = p.start + p.size;
    }
    if d.size > at {
        segs.push((d.size - at, None));
    }
    for (_, s) in &d.free {
        free_total += s;
    }
    if free_total > 0 || d.parts.is_empty() {
        legend.push((tr("Free").to_string(), if d.parts.is_empty() { d.size } else { free_total }, None));
    }
    v.append(&bar_view(segs));
    v.append(&legend_view(&legend));
    v.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let used: u64 = d.parts.iter().map(|p| p.size).sum();
    v.append(&info_view(&[
        (tr("Partitions"), d.parts.len().to_string()),
        (tr("Capacity"), human_size(d.size)),
        (tr("Unpartitioned"), human_size(free_total)),
        (tr("Partitioned"), human_size(used)),
        (tr("Partition map"), table_name(&d.table)),
        (tr("Connection"), connection(d)),
        (tr("Device"), d.path.trim_start_matches("/dev/").to_string()),
        (tr("Serial number"), if d.serial.is_empty() { "—".into() } else { d.serial.clone() }),
    ]));
    scroll(v)
}

fn part_view(d: &Drive, p: &Part) -> gtk::Widget {
    let v = view_box();
    let icon_name = if p.parttype == CHRONOS_PARTTYPE { "com.man.ChronosDrive" } else { d.icon() };
    v.append(&header_view(icon_name, &part_name(p), &kind_text(p), p.size, tr("Partition")));
    v.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let color = part_color(p, d.parts.iter().position(|x| x.path == p.path).unwrap_or(0));
    let mut p = p.clone();
    if p.parttype == CHRONOS_PARTTYPE && p.used.is_none() {
        // Chronos knows how full its disk is.
        let cfg: Option<ChronosConfig> = std::fs::read_to_string(CHRONOS_CONFIG).ok().and_then(|t| serde_json::from_str(&t).ok());
        let st: Option<ChronosStatus> = std::fs::read_to_string(CHRONOS_STATUS).ok().and_then(|t| serde_json::from_str(&t).ok());
        if let (Some(c), Some(st)) = (cfg.and_then(|c| c.disk), st) {
            if c.uuid == p.uuid && st.disk_size > 0 {
                p.avail = Some(st.disk_free);
                p.used = Some(st.disk_size.saturating_sub(st.disk_free));
            }
        }
    }
    let p = &p;
    match (p.used, p.avail) {
        (Some(u), Some(a)) => {
            let other = p.size.saturating_sub(u + a);
            let mut segs = vec![(u, Some(color))];
            let mut legend = vec![(tr("Used").to_string(), u, Some(color))];
            if other > p.size / 50 {
                segs.push((other, Some((0.6, 0.6, 0.6))));
                legend.push((tr("Reserved").to_string(), other, Some((0.6, 0.6, 0.6))));
            }
            segs.push((a, None));
            legend.push((tr("Free").to_string(), a, None));
            v.append(&bar_view(segs));
            v.append(&legend_view(&legend));
        }
        _ => {
            v.append(&bar_view(vec![(p.size, Some(color))]));
            let hint = if p.parttype == CHRONOS_PARTTYPE {
                tr("Only Chronos writes to this disk. Open Chronos to see your backups.")
            } else if p.fstype == "crypto_LUKS" && !p.unlocked {
                tr("Unlock it to see how full it is.")
            } else if p.fstype.is_empty() || p.fstype == "swap" {
                ""
            } else {
                tr("Mount it to see how full it is.")
            };
            if !hint.is_empty() {
                v.append(&label(hint, &["dim-label"]));
            }
        }
    }
    v.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let mount = if p.mountpoints.is_empty() {
        tr("Not mounted").to_string()
    } else {
        let mut m = p.mountpoints.clone();
        m.sort_by_key(|x| x.len());
        m.join(", ")
    };
    let fs = if p.fsver.is_empty() { fs_name(&p.fstype) } else { format!("{} {}", fs_name(&p.fstype), p.fsver) };
    v.append(&info_view(&[
        (tr("Mount point"), mount),
        (tr("Capacity"), human_size(p.size)),
        (tr("Available"), p.avail.map(human_size).unwrap_or_else(|| "—".into())),
        (tr("Used"), p.used.map(human_size).unwrap_or_else(|| "—".into())),
        (tr("Type"), if p.fstype.is_empty() { "—".into() } else { fs }),
        (tr("Owner disk"), d.model.clone()),
        (tr("UUID"), if p.uuid.is_empty() { "—".into() } else { p.uuid.clone() }),
        (tr("Connection"), connection(d)),
        (tr("Device"), p.path.trim_start_matches("/dev/").to_string()),
    ]));
    scroll(v)
}

fn scroll(v: gtk::Box) -> gtk::Widget {
    let clamp = adw::Clamp::builder().maximum_size(900).child(&v).build();
    gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&clamp).build().upcast()
}

// ─────────────────────────── Actions ───────────────────────────

const FORMATS: &[(&str, &str, &str)] = &[
    ("exfat", "exFAT", "Works with MAN, Windows and Mac. Best for USB disks."),
    ("ext4", "Ext4", "For MAN and Linux only."),
    ("ntfs", "NTFS", "For Windows."),
    ("fat32", "FAT32", "For older devices. Files up to 4 GB."),
    ("btrfs", "Btrfs", "For MAN and Linux, with snapshots."),
    ("chronos", "MAN Chronos Disk", "For backups of this computer with Chronos."),
];

fn tr_format(i: usize) -> String {
    let (_, name, desc) = FORMATS[i];
    let desc = match i {
        0 => tr("Works with MAN, Windows and Mac. Best for USB disks."),
        1 => tr("For MAN and Linux only."),
        2 => tr("For Windows."),
        3 => tr("For older devices. Files up to 4 GB."),
        4 => tr("For MAN and Linux, with snapshots."),
        5 => tr("For backups of this computer with Chronos."),
        _ => desc,
    };
    format!("{name} — {desc}")
}

async fn run_change(ctx: &C, req: Request, working: &str) {
    if ctx.busy.get() {
        return;
    }
    ctx.busy.set(true);
    ctx.toast(working);
    let r = backend::call(&req, |_| {}).await;
    ctx.busy.set(false);
    match r {
        Ok(m) => ctx.toast(&crate::i18n::tr_dyn(&m)),
        Err(f) => {
            let d = adw::AlertDialog::new(Some(tr("That Did Not Work")), Some(&f.message));
            d.add_response("ok", tr("_OK"));
            d.present(Some(&ctx.window));
        }
    }
    ctx.reload(true);
}

/// Name + format form, used by Erase and Partition. `size`: (min GB, max GB) for a new partition.
fn format_dialog(ctx: &C, title: &str, body: &str, action: &str, size: Option<(f64, f64)>, allow_chronos: bool, on_ok: impl Fn(String, String, f64) + 'static) {
    let dialog = adw::AlertDialog::new(Some(title), Some(body));
    let lb = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).margin_top(6).build();
    lb.add_css_class("boxed-list");
    let name = adw::EntryRow::builder().title(tr("Name")).text(tr("Untitled")).build();
    let count = if allow_chronos { FORMATS.len() } else { FORMATS.len() - 1 };
    let labels: Vec<String> = (0..count).map(tr_format).collect();
    let model = gtk::StringList::new(&labels.iter().map(String::as_str).collect::<Vec<_>>());
    let fmt = adw::ComboRow::builder().title(tr("Format")).model(&model).build();
    lb.append(&name);
    lb.append(&fmt);
    let spin = size.map(|(min, max)| {
        let s = adw::SpinRow::with_range(min, max, 1.0);
        s.set_title(tr("Size in GB"));
        s.set_value(max);
        lb.append(&s);
        s
    });
    {
        let name = name.clone();
        fmt.connect_selected_notify(move |f| {
            let chronos = FORMATS.get(f.selected() as usize).is_some_and(|x| x.0 == "chronos");
            name.set_sensitive(!chronos);
        });
    }
    dialog.set_extra_child(Some(&lb));
    dialog.add_response("cancel", tr("_Cancel"));
    dialog.add_response("ok", action);
    dialog.set_response_appearance("ok", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.connect_response(None, move |_, r| {
        if r == "ok" {
            let f = FORMATS[fmt.selected() as usize % FORMATS.len()].0.to_string();
            on_ok(f, name.text().to_string(), spin.as_ref().map(|s| s.value()).unwrap_or(0.0));
        }
    });
    dialog.present(Some(&ctx.window));
}

fn erase(ctx: &C) {
    let Some((d, part)) = ctx.selected() else { return };
    let c = ctx.clone();
    match part {
        None => {
            let body = trf("Everything on “{disk}” ({size}) is deleted: all its partitions and files. This cannot be undone.", &[("disk", &d.model), ("size", &human_size(d.size))]);
            format_dialog(ctx, &trf("Erase “{disk}”?", &[("disk", &d.model)]), &body, tr("_Erase"), None, true, move |format, name, _| {
                let c = c.clone();
                let d = d.clone();
                glib::spawn_future_local(async move {
                    let req = if format == "chronos" {
                        Request::ChronosSetup { target: ChronosTarget::WholeDisk { disk: d.path.clone(), token: d.token() }, password: None, frequency: Frequency::Hourly }
                    } else {
                        Request::DiskErase { disk: d.path.clone(), token: d.token(), format, name }
                    };
                    run_change(&c, req, tr("Erasing…")).await;
                });
            });
        }
        Some(p) => {
            let body = trf("Everything on “{name}” ({size}) is deleted. The other partitions of the disk stay as they are.", &[("name", &part_name(&p)), ("size", &human_size(p.size))]);
            format_dialog(ctx, &trf("Erase “{name}”?", &[("name", &part_name(&p))]), &body, tr("_Erase"), None, false, move |format, name, _| {
                let (c, device) = (c.clone(), p.path.clone());
                glib::spawn_future_local(async move {
                    run_change(&c, Request::PartitionFormat { device, format, name }, tr("Erasing…")).await;
                });
            });
        }
    }
}

fn add_partition(ctx: &C) {
    let Some((d, _)) = ctx.selected() else { return };
    let Some(&(start, size)) = d.free.iter().max_by_key(|f| f.1) else {
        ctx.toast(tr("There is no free space on this disk. Make a partition smaller or delete one first."));
        return;
    };
    const GB: f64 = 1_000_000_000.0;
    let max = (size as f64 / GB).floor().max(1.0);
    let body = trf("A new partition in the free space of “{disk}” (up to {size}). Nothing else on the disk changes.", &[("disk", &d.model), ("size", &human_size(size))]);
    let c = ctx.clone();
    format_dialog(ctx, tr("New Partition"), &body, tr("_Create"), Some((1.0, max)), true, move |format, name, gb| {
        let (c, d) = (c.clone(), d.clone());
        let bytes = ((gb * GB) as u64).min(size);
        glib::spawn_future_local(async move {
            let req = if format == "chronos" {
                Request::ChronosSetup { target: ChronosTarget::FreeSpace { disk: d.path.clone(), token: d.token(), start, size: bytes.max(CHRONOS_MIN.min(size)) }, password: None, frequency: Frequency::Hourly }
            } else {
                Request::PartitionCreate { disk: d.path.clone(), token: d.token(), start, size: bytes, format, name }
            };
            run_change(&c, req, tr("Creating the partition…")).await;
        });
    });
}

fn remove_partition(ctx: &C) {
    let Some((_, Some(p))) = ctx.selected() else { return };
    let d = adw::AlertDialog::new(
        Some(&trf("Delete “{name}”?", &[("name", &part_name(&p))])),
        Some(&trf("The partition and all its files ({size}) are deleted. Its space becomes free space. This cannot be undone.", &[("size", &human_size(p.size))])),
    );
    d.add_response("cancel", tr("_Cancel"));
    d.add_response("delete", tr("_Delete"));
    d.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
    d.set_default_response(Some("cancel"));
    let c = ctx.clone();
    d.connect_response(None, move |_, r| {
        if r == "delete" {
            let (c, device) = (c.clone(), p.path.clone());
            glib::spawn_future_local(async move {
                run_change(&c, Request::PartitionDelete { device }, tr("Deleting…")).await;
            });
        }
    });
    d.present(Some(&ctx.window));
}

fn first_aid(ctx: &C) {
    let Some((_, Some(p))) = ctx.selected() else { return };
    let d = adw::AlertDialog::new(
        Some(&trf("Check “{name}”?", &[("name", &part_name(&p))])),
        Some(tr("First Aid looks for problems on the partition and repairs them. A mounted partition may be unmounted while it is checked.")),
    );
    d.add_response("cancel", tr("_Cancel"));
    d.add_response("run", tr("_Check"));
    d.set_response_appearance("run", adw::ResponseAppearance::Suggested);
    let c = ctx.clone();
    d.connect_response(None, move |_, r| {
        if r == "run" {
            let (c, device) = (c.clone(), p.path.clone());
            glib::spawn_future_local(async move {
                run_change(&c, Request::DiskCheck { device }, tr("Checking… this can take a while.")).await;
            });
        }
    });
    d.present(Some(&ctx.window));
}

/// udisksctl as the user (udisks asks for a password itself when needed).
fn udisks(ctx: &C, args: Vec<String>, input: Option<String>) {
    let ctx = ctx.clone();
    glib::spawn_future_local(async move {
        let mut argv: Vec<&std::ffi::OsStr> = vec![std::ffi::OsStr::new("udisksctl")];
        argv.extend(args.iter().map(std::ffi::OsStr::new));
        let flags = gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_PIPE | if input.is_some() { gio::SubprocessFlags::STDIN_PIPE } else { gio::SubprocessFlags::NONE };
        let proc = match gio::Subprocess::newv(&argv, flags) {
            Ok(p) => p,
            Err(e) => return ctx.toast(&e.to_string()),
        };
        let r = proc.communicate_utf8_future(input).await;
        match r {
            Ok((_, err)) if !proc.is_successful() => {
                let msg = err.map(|e| e.to_string()).unwrap_or_default();
                let line = msg.lines().last().unwrap_or("").rsplit(": ").next().unwrap_or("").to_string();
                ctx.toast(&if line.is_empty() { tr("That did not work.").to_string() } else { line });
            }
            Err(e) => ctx.toast(&e.to_string()),
            _ => {}
        }
        ctx.reload(true);
    });
}

fn mount_action(ctx: &C) {
    let Some((d, part)) = ctx.selected() else { return };
    match part {
        None => udisks(ctx, vec!["power-off".into(), "-b".into(), d.path.clone()], None),
        Some(p) if !p.mountpoints.is_empty() => {
            if p.unlocked {
                // Unmount the filesystem inside, then lock it again.
                let ctx2 = ctx.clone();
                let dev = p.path.clone();
                let holder = std::fs::read_dir(format!("/sys/class/block/{}/holders", dev.rsplit('/').next().unwrap_or("")))
                    .ok()
                    .and_then(|mut r| r.next())
                    .and_then(|e| e.ok())
                    .map(|e| format!("/dev/{}", e.file_name().to_string_lossy()));
                if let Some(h) = holder {
                    udisks(&ctx2, vec!["unmount".into(), "-b".into(), h], None);
                }
                udisks(ctx, vec!["lock".into(), "-b".into(), dev], None);
            } else {
                udisks(ctx, vec!["unmount".into(), "-b".into(), p.path.clone()], None);
            }
        }
        Some(p) if p.fstype == "crypto_LUKS" && !p.unlocked => {
            let dialog = adw::AlertDialog::new(Some(&trf("Unlock “{name}”", &[("name", &part_name(&p))])), Some(tr("Type the password of this encrypted partition.")));
            let pw = gtk::PasswordEntry::builder().show_peek_icon(true).activates_default(true).build();
            dialog.set_extra_child(Some(&pw));
            dialog.add_response("cancel", tr("_Cancel"));
            dialog.add_response("unlock", tr("_Unlock"));
            dialog.set_default_response(Some("unlock"));
            dialog.set_response_appearance("unlock", adw::ResponseAppearance::Suggested);
            let c = ctx.clone();
            dialog.connect_response(None, move |_, r| {
                if r == "unlock" {
                    udisks(&c, vec!["unlock".into(), "-b".into(), p.path.clone(), "--key-file".into(), "/dev/stdin".into()], Some(pw.text().to_string()));
                }
            });
            dialog.present(Some(&ctx.window));
        }
        Some(p) => udisks(ctx, vec!["mount".into(), "-b".into(), p.path.clone()], None),
    }
}

fn info_dialog(ctx: &C) {
    let Some((d, part)) = ctx.selected() else { return };
    let dev = part.as_ref().map(|p| p.path.clone()).unwrap_or_else(|| d.path.clone());
    let out = std::process::Command::new("lsblk").args(["-b", "-P", "-o", "NAME,TYPE,SIZE,MODEL,SERIAL,VENDOR,TRAN,RM,RO,FSTYPE,FSVER,LABEL,UUID,PARTTYPE,PARTTYPENAME,PARTLABEL,PARTUUID,PTTYPE,PTUUID,MOUNTPOINTS,FSUSED,FSAVAIL,LOG-SEC,PHY-SEC,ROTA,DISC-GRAN", "-d", &dev]).output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let mut lines = vec![];
    for pair in text.split("\" ").map(|x| x.trim_end_matches(['"', '\n'])) {
        if let Some((k, v)) = pair.split_once("=\"") {
            if !v.is_empty() {
                lines.push(format!("{k}: {v}"));
            }
        }
    }
    let title = part.as_ref().map(part_name).unwrap_or(d.model.clone());
    details_dialog(&ctx.window, &title, &lines.join("\n"));
}

// ─────────────────────────── Start ───────────────────────────

fn tool_button(icon_name: &str, text: &str, tip: &str) -> (gtk::Button, adw::ButtonContent) {
    let content = adw::ButtonContent::builder().icon_name(icon_name).label(text).build();
    let b = gtk::Button::builder().child(&content).tooltip_text(tip).build();
    (b, content)
}

pub fn run(app: &adw::Application) {
    load_css();
    let provider = gtk::CssProvider::new();
    provider.load_from_string(CSS);
    if let Some(display) = gtk::gdk::Display::default() {
        #[allow(deprecated)]
        gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
    }
    let window = adw::ApplicationWindow::builder().application(app).title(tr("Disks")).default_width(1040).default_height(680).width_request(360).height_request(360).build();

    // Sidebar: the drives and their partitions.
    let sidebar = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Single).build();
    sidebar.add_css_class("navigation-sidebar");
    sidebar.add_css_class("disks-sidebar");
    let side_tv = adw::ToolbarView::new();
    let side_header = adw::HeaderBar::new();
    let (add, _) = tool_button("list-add-symbolic", "", tr("New Partition"));
    let (remove, _) = tool_button("list-remove-symbolic", "", tr("Delete Partition"));
    let linked = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    linked.add_css_class("linked");
    linked.append(&add);
    linked.append(&remove);
    side_header.pack_start(&linked);
    side_tv.add_top_bar(&side_header);
    side_tv.set_content(Some(&gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&sidebar).build()));
    let side_page = adw::NavigationPage::builder().title(tr("Disks")).child(&side_tv).build();

    // Content: toolbar like a disk utility, then the picture of the selection.
    let content = gtk::Box::builder().orientation(gtk::Orientation::Vertical).vexpand(true).build();
    let content_tv = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    header.add_css_class("disks-toolbar");
    let (aid, _) = tool_button("emblem-ok-symbolic", tr("First Aid"), tr("Check and repair"));
    let (partition, _) = tool_button("drive-multidisk-symbolic", tr("Partition"), tr("Make a new partition in free space"));
    let (erase_b, _) = tool_button("edit-clear-all-symbolic", tr("Erase"), tr("Erase and format"));
    let (mount, mount_content) = tool_button("folder-symbolic", tr("Mount"), tr("Mount, unmount or eject"));
    let (info, _) = tool_button("help-about-symbolic", "", tr("Info"));
    header.pack_start(&aid);
    header.pack_start(&partition);
    header.pack_start(&erase_b);
    header.pack_start(&mount);
    header.pack_end(&info);
    content_tv.add_top_bar(&header);
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&content));
    content_tv.set_content(Some(&toasts));
    let content_page = adw::NavigationPage::builder().title(tr("Disks")).child(&content_tv).build();

    let split = adw::NavigationSplitView::builder().sidebar(&side_page).content(&content_page).min_sidebar_width(240.0).max_sidebar_width(320.0).build();
    let bp = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 640sp").unwrap());
    bp.add_setter(&split, "collapsed", Some(&true.to_value()));
    window.add_breakpoint(bp);
    window.set_content(Some(&split));

    let ctx: C = Rc::new(Ctx {
        window: window.clone(),
        toasts,
        sidebar: sidebar.clone(),
        content,
        split: split.clone(),
        drives: RefCell::default(),
        raw: RefCell::default(),
        sel: RefCell::default(),
        rows: RefCell::default(),
        filling: Cell::new(false),
        busy: Cell::new(false),
        aid: aid.clone(),
        partition: partition.clone(),
        erase: erase_b.clone(),
        mount: mount.clone(),
        mount_content,
        info: info.clone(),
        add: add.clone(),
        remove: remove.clone(),
    });
    {
        let ctx = ctx.clone();
        sidebar.connect_row_selected(move |_, row| {
            if ctx.filling.get() {
                return;
            }
            let Some(row) = row else { return };
            let sel = ctx.rows.borrow().iter().find(|(r, _)| r == row).map(|(_, s)| s.clone());
            if sel.is_some() {
                *ctx.sel.borrow_mut() = sel;
                ctx.show();
                ctx.split.set_show_content(true);
            }
        });
    }
    let bind = |b: &gtk::Button, f: fn(&C)| {
        let ctx = ctx.clone();
        b.connect_clicked(move |_| f(&ctx));
    };
    bind(&aid, first_aid);
    bind(&partition, add_partition);
    bind(&add, add_partition);
    bind(&remove, remove_partition);
    bind(&erase_b, erase);
    bind(&mount, mount_action);
    bind(&info, info_dialog);
    ctx.reload(true);
    {
        // Disks come and go: look again every few seconds.
        let ctx = ctx.clone();
        glib::timeout_add_local(std::time::Duration::from_secs(3), move || {
            if !ctx.busy.get() {
                ctx.reload(false);
            }
            glib::ControlFlow::Continue
        });
    }
    window.present();
}

pub fn main() -> glib::ExitCode {
    crate::drawing::start();
    let app = adw::Application::builder().application_id("com.man.Disks").build();
    app.connect_activate(|app| {
        if let Some(w) = app.active_window() {
            w.present();
        } else {
            run(app);
        }
    });
    app.run()
}
