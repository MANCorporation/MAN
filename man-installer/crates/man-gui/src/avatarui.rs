//! Profile picture for MAN Setup's account page: MAN's pictures, an emoji or
//! initials on a colour, or a photo. Same choices, colours and stored format
//! as Settings > Users > Profile Picture (which also has the camera), so the
//! picture opens there as it was made here.
use crate::i18n::tr;
use adw::prelude::*;
use gtk::{gdk, glib, graphene, gsk};
use std::cell::RefCell;
use std::rc::Rc;

pub const SIZE: f32 = 512.0;
const FACES_DIR: &str = "/usr/share/pixmaps/faces";

/// Background colours (top, bottom), in Settings' order.
pub const COLOURS: [(&str, &str); 10] = [
    ("#7db9ff", "#2a6fdb"),
    ("#72e6da", "#15998b"),
    ("#94e48c", "#2e9e3e"),
    ("#ffe170", "#e5a50a"),
    ("#ffb36b", "#e66100"),
    ("#ff8f85", "#d3352f"),
    ("#ffa3d4", "#d6337f"),
    ("#c9a5ff", "#7a3fd1"),
    ("#d2b394", "#7d5a3c"),
    ("#bcc2ca", "#5e6670"),
];

const EMOJIS: [&str; 56] = [
    "😀", "😎", "🥳", "😇", "🤓", "🤠", "😺", "👻", "👽", "🤖", "🦊", "🐱", "🐶", "🐼", "🐨", "🦁", "🐯", "🐸", "🐵", "🦄",
    "🐧", "🐢", "🐙", "🦋", "🐝", "🌸", "🌻", "🌵", "🍀", "🍁", "🌈", "⭐", "🔥", "⚡", "🌙", "🍕", "🍩", "🍓", "🍉", "🥑",
    "⚽", "🏀", "🎮", "🎸", "🎧", "🚀", "🚗", "💻", "📷", "🎨", "📚", "☕", "🎁", "💎", "❤️", "👑",
];

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Face(String),
    Emoji(String),
    Initials,
    Photo,
}

/// What the picture is made of.
#[derive(Clone, Debug)]
pub struct Choice {
    pub kind: Kind,
    pub colour: usize,
    /// Letters typed by the person; None: the initials of their name.
    pub letters: Option<String>,
    pub photo: Option<gdk::Texture>,
}

/// GLib's g_str_hash, as Settings and the login screen pick a colour with it.
fn str_hash(s: &str) -> u32 {
    s.bytes().fold(5381u32, |h, b| h.wrapping_mul(33).wrapping_add(b as i8 as i32 as u32))
}

impl Choice {
    /// Initials on the account's own colour (not the grey one).
    pub fn default_for(username: &str) -> Choice {
        Choice { kind: Kind::Initials, colour: (str_hash(username) % (COLOURS.len() as u32 - 1)) as usize, letters: None, photo: None }
    }

    fn letters_for(&self, name: &str) -> String {
        self.letters.clone().unwrap_or_else(|| initials_of(name))
    }

    /// The "man-avatar" PNG text Settings reads to open on this choice.
    fn spec(&self, name: &str) -> String {
        let hex = |t: &str| t.chars().map(|c| format!("{:x}", c as u32)).collect::<Vec<_>>().join("-");
        match &self.kind {
            Kind::Face(p) => format!("face:{p}"),
            Kind::Emoji(e) => format!("emoji:{}:{}", self.colour, hex(e)),
            Kind::Initials => format!("initials:{}:{}", self.colour, hex(&self.letters_for(name))),
            Kind::Photo => "photo".into(),
        }
    }
}

/// First letters of the first and last words, as capitals.
pub fn initials_of(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let first = words.first().and_then(|w| w.chars().next());
    let last = if words.len() > 1 { words.last().and_then(|w| w.chars().next()) } else { None };
    first.into_iter().chain(last).collect::<String>().to_uppercase()
}

fn rgba(hex: &str) -> gdk::RGBA {
    gdk::RGBA::parse(hex).unwrap_or(gdk::RGBA::BLACK)
}

fn append_square(snap: &gtk::Snapshot, tex: &gdk::Texture) {
    let (w, h) = (tex.width() as f32, tex.height() as f32);
    let scale = SIZE / w.min(h);
    snap.push_clip(&graphene::Rect::new(0.0, 0.0, SIZE, SIZE));
    snap.append_scaled_texture(
        tex,
        gsk::ScalingFilter::Trilinear,
        &graphene::Rect::new((SIZE - w * scale) / 2.0, (SIZE - h * scale) / 2.0, w * scale, h * scale),
    );
    snap.pop();
}

fn append_text(widget: &gtk::Widget, snap: &gtk::Snapshot, text: &str, emoji: bool) {
    let layout = widget.create_pango_layout(Some(text));
    let (mut desc, size) = if emoji {
        (gtk::pango::FontDescription::from_string("Noto Color Emoji"), SIZE * 0.52)
    } else {
        let mut d = layout.context().font_description().unwrap_or_default();
        d.set_weight(gtk::pango::Weight::Bold);
        let n = text.chars().count();
        (d, SIZE * if n <= 1 { 0.50 } else if n == 2 { 0.40 } else { 0.31 })
    };
    desc.set_absolute_size(f64::from(size) * f64::from(gtk::pango::SCALE));
    layout.set_font_description(Some(&desc));
    let (ink, _) = layout.pixel_extents();
    if ink.width() <= 0 {
        return;
    }
    snap.save();
    snap.translate(&graphene::Point::new(
        (SIZE - ink.width() as f32) / 2.0 - ink.x() as f32,
        (SIZE - ink.height() as f32) / 2.0 - ink.y() as f32,
    ));
    snap.append_layout(&layout, &gdk::RGBA::WHITE);
    snap.restore();
}

/// The picture, 512 × 512, drawn with `widget`'s window (it must be shown).
pub fn render(widget: &impl IsA<gtk::Widget>, choice: &Choice, name: &str) -> Option<gdk::Texture> {
    let widget = widget.upcast_ref::<gtk::Widget>();
    let renderer = widget.native()?.renderer()?;
    let snap = gtk::Snapshot::new();
    match &choice.kind {
        Kind::Face(path) => append_square(&snap, &gdk::Texture::from_filename(path).ok()?),
        Kind::Photo => append_square(&snap, choice.photo.as_ref()?),
        Kind::Emoji(_) | Kind::Initials => {
            let (top, bottom) = COLOURS[choice.colour.min(COLOURS.len() - 1)];
            snap.append_linear_gradient(
                &graphene::Rect::new(0.0, 0.0, SIZE, SIZE),
                &graphene::Point::new(0.0, 0.0),
                &graphene::Point::new(0.0, SIZE),
                &[gsk::ColorStop::new(0.0, rgba(top)), gsk::ColorStop::new(1.0, rgba(bottom))],
            );
            let (text, emoji) = match &choice.kind {
                Kind::Emoji(e) => (e.clone(), true),
                _ => (choice.letters_for(name), false),
            };
            if !text.is_empty() {
                append_text(widget, &snap, &text, emoji);
            }
        }
    }
    let node = snap.to_node()?;
    Some(renderer.render_texture(&node, Some(&graphene::Rect::new(0.0, 0.0, SIZE, SIZE))))
}

/// PNG bytes for the account picture, with what it was made of for Settings.
pub fn png(texture: &gdk::Texture, choice: &Choice, name: &str) -> Vec<u8> {
    let bytes = texture.save_to_png_bytes();
    with_text(&bytes, &[("source", if matches!(choice.kind, Kind::Face(_)) { "gnome-face" } else { "gnome-custom" }), ("man-avatar", &choice.spec(name))])
}

/// Adds tEXt chunks after the PNG header chunk.
fn with_text(png: &[u8], texts: &[(&str, &str)]) -> Vec<u8> {
    const IHDR_END: usize = 8 + 4 + 4 + 13 + 4;
    if png.len() < IHDR_END || &png[12..16] != b"IHDR" {
        return png.to_vec();
    }
    let mut out = png[..IHDR_END].to_vec();
    for (k, v) in texts {
        let mut data = k.as_bytes().to_vec();
        data.push(0);
        data.extend(v.bytes().filter(u8::is_ascii));
        out.extend((data.len() as u32).to_be_bytes());
        let mut chunk = b"tEXt".to_vec();
        chunk.extend(&data);
        out.extend(&chunk);
        out.extend(crc32(&chunk).to_be_bytes());
    }
    out.extend(&png[IHDR_END..]);
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn faces() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(FACES_DIR)
        .map(|d| d.flatten().map(|e| e.path().to_string_lossy().into_owned()).filter(|p| p.ends_with(".png") || p.ends_with(".jpg")).collect())
        .unwrap_or_default();
    // MAN's own pictures first.
    v.sort_by_key(|p| (!p.rsplit('/').next().unwrap_or("").starts_with("man-"), p.clone()));
    v
}

const CSS: &str = "
.man-avatar-badge { border-radius: 9999px; background-color: var(--card-bg-color); color: var(--window-fg-color); box-shadow: 0 1px 4px alpha(black, 0.3); }
.man-swatch { min-width: 30px; min-height: 30px; padding: 0; border-radius: 9999px; box-shadow: inset 0 0 0 1px alpha(black, 0.12); }
.man-swatch:checked { outline: 3px solid var(--accent-color); outline-offset: 2px; }
.man-emoji { font-family: 'Noto Color Emoji'; font-size: 26px; min-width: 40px; min-height: 40px; }
.man-initials-entry { font-size: 28px; font-weight: bold; min-height: 52px; }
";

pub fn load_css() {
    thread_local!(static DONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    if DONE.with(|d| d.replace(true)) {
        return;
    }
    let mut css = CSS.to_string();
    for (i, (top, bottom)) in COLOURS.iter().enumerate() {
        css += &format!(".man-swatch-{i} {{ background-image: linear-gradient(to bottom, {top}, {bottom}); }}\n");
    }
    let provider = gtk::CssProvider::new();
    provider.load_from_string(&css);
    if let Some(display) = gdk::Display::default() {
        #[allow(deprecated)]
        gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}

/// The Profile Picture dialog. `done` gets the choice and its picture.
pub fn picker(parent: &impl IsA<gtk::Widget>, name: &str, current: Choice, done: impl Fn(Choice, gdk::Texture) + 'static) {
    load_css();
    let name = name.to_string();
    let choice = Rc::new(RefCell::new(current));
    let result: Rc<RefCell<Option<gdk::Texture>>> = Rc::default();

    let dialog = adw::Dialog::builder().title(tr("Profile Picture")).content_width(540).content_height(640).build();
    let header = adw::HeaderBar::builder().show_start_title_buttons(false).show_end_title_buttons(false).build();
    let cancel = gtk::Button::with_mnemonic(tr("_Cancel"));
    let save = gtk::Button::with_mnemonic(tr("_Save"));
    save.add_css_class("suggested-action");
    header.pack_start(&cancel);
    header.pack_end(&save);

    let preview = adw::Avatar::builder().size(128).show_initials(true).text(name.as_str()).halign(gtk::Align::Center).build();
    let stack = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).vhomogeneous(false).build();

    let update: Rc<dyn Fn()> = {
        let (choice, result, preview, dialog, name, save) = (choice.clone(), result.clone(), preview.clone(), dialog.clone(), name.clone(), save.clone());
        Rc::new(move || {
            let tex = render(&dialog, &choice.borrow(), &name);
            preview.set_custom_image(tex.as_ref());
            save.set_sensitive(tex.is_some());
            *result.borrow_mut() = tex;
        })
    };

    // Tabs
    let tabs = gtk::Box::builder().halign(gtk::Align::Center).homogeneous(true).build();
    tabs.add_css_class("linked");
    let mut first: Option<gtk::ToggleButton> = None;
    let mut tab_buttons = vec![];
    for (id, label) in [("pictures", tr("Pictures")), ("emoji", tr("Emoji")), ("initials", tr("Initials")), ("photo", tr("Photo"))] {
        let b = gtk::ToggleButton::builder().label(label).build();
        if let Some(f) = &first {
            b.set_group(Some(f));
        } else {
            first = Some(b.clone());
        }
        tabs.append(&b);
        tab_buttons.push((id, b));
    }

    // Colours
    let colour_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let colour_label = label_caption(tr("Background"));
    let swatches = gtk::Box::builder().spacing(10).halign(gtk::Align::Center).build();
    let mut colour_buttons: Vec<gtk::ToggleButton> = vec![];
    for i in 0..COLOURS.len() {
        let b = gtk::ToggleButton::new();
        b.add_css_class("man-swatch");
        b.add_css_class(&format!("man-swatch-{i}"));
        if let Some(f) = colour_buttons.first() {
            b.set_group(Some(f));
        }
        {
            let (choice, update) = (choice.clone(), update.clone());
            b.connect_toggled(move |b| {
                if b.is_active() && choice.borrow().colour != i {
                    choice.borrow_mut().colour = i;
                    update();
                }
            });
        }
        swatches.append(&b);
        colour_buttons.push(b);
    }
    colour_buttons[choice.borrow().colour.min(COLOURS.len() - 1)].set_active(true);
    colour_box.append(&colour_label);
    colour_box.append(&swatches);

    // Pictures
    let faces_box = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::Single).homogeneous(true).max_children_per_line(5).min_children_per_line(3).column_spacing(12).row_spacing(12).valign(gtk::Align::Start).build();
    for path in faces() {
        let av = adw::Avatar::new(72, None, false);
        if let Ok(t) = gdk::Texture::from_filename(&path) {
            av.set_custom_image(Some(&t));
        }
        let child = gtk::FlowBoxChild::new();
        child.set_child(Some(&av));
        unsafe { child.set_data("path", path.clone()) };
        faces_box.append(&child);
    }
    {
        let (choice, update) = (choice.clone(), update.clone());
        faces_box.connect_child_activated(move |_, child| {
            if let Some(p) = unsafe { child.data::<String>("path") } {
                choice.borrow_mut().kind = Kind::Face(unsafe { p.as_ref() }.clone());
                update();
            }
        });
    }
    stack.add_named(&faces_box, Some("pictures"));

    // Emoji
    let emoji_box = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::Single).homogeneous(true).min_children_per_line(6).max_children_per_line(8).column_spacing(4).row_spacing(4).build();
    for e in EMOJIS {
        let l = gtk::Label::new(Some(e));
        l.add_css_class("man-emoji");
        let child = gtk::FlowBoxChild::new();
        child.set_child(Some(&l));
        unsafe { child.set_data("emoji", e.to_string()) };
        emoji_box.append(&child);
    }
    {
        let (choice, update) = (choice.clone(), update.clone());
        emoji_box.connect_child_activated(move |_, child| {
            if let Some(e) = unsafe { child.data::<String>("emoji") } {
                choice.borrow_mut().kind = Kind::Emoji(unsafe { e.as_ref() }.clone());
                update();
            }
        });
    }
    stack.add_named(&emoji_box, Some("emoji"));

    // Initials
    let initials = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).valign(gtk::Align::Start).margin_top(12).build();
    let entry = gtk::Entry::builder().xalign(0.5).width_chars(5).halign(gtk::Align::Center).build();
    entry.add_css_class("man-initials-entry");
    entry.set_text(&choice.borrow().letters_for(&name));
    {
        let (choice, update) = (choice.clone(), update.clone());
        entry.connect_changed(move |e| {
            let text = e.text().to_string();
            let fixed: String = text.to_uppercase().chars().take(3).collect();
            if fixed != text {
                e.set_text(&fixed);
                e.set_position(-1);
                return;
            }
            {
                let mut c = choice.borrow_mut();
                c.kind = Kind::Initials;
                c.letters = Some(fixed);
            }
            update();
        });
    }
    initials.append(&label_caption(tr("Letters")));
    initials.append(&entry);
    stack.add_named(&initials, Some("initials"));

    // Photo: the middle of the picture, as a square.
    let photo = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).valign(gtk::Align::Start).margin_top(12).build();
    let photo_icon = icon("image-x-generic-symbolic");
    photo_icon.set_pixel_size(64);
    photo_icon.add_css_class("dim-label");
    let choose = crate::ui::pill(tr("Choose a Photo…"), Some("suggested-action"));
    photo.append(&photo_icon);
    photo.append(&crate::ui::label(tr("Use a photo from your computer."), &["dim-label"]));
    photo.append(&choose);
    {
        let (choice, update, dialog) = (choice.clone(), update.clone(), dialog.clone());
        choose.connect_clicked(move |_| {
            let fd = gtk::FileDialog::builder().title(tr("Choose a Photo…")).modal(true).build();
            let filter = gtk::FileFilter::new();
            filter.add_pixbuf_formats();
            let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
            filters.append(&filter);
            fd.set_filters(Some(&filters));
            let (choice, update) = (choice.clone(), update.clone());
            let window = dialog.root().and_downcast::<gtk::Window>();
            fd.open(window.as_ref(), gtk::gio::Cancellable::NONE, move |r| {
                if let Some(t) = r.ok().and_then(|f| gdk::Texture::from_file(&f).ok()) {
                    let mut c = choice.borrow_mut();
                    c.kind = Kind::Photo;
                    c.photo = Some(t);
                    drop(c);
                    update();
                }
            });
        });
    }
    stack.add_named(&photo, Some("photo"));

    let show_tab = {
        let (stack, colour_box) = (stack.clone(), colour_box.clone());
        move |id: &str| {
            stack.set_visible_child_name(id);
            colour_box.set_visible(id == "emoji" || id == "initials");
        }
    };
    for (id, b) in &tab_buttons {
        let (show_tab, choice, update, id) = (show_tab.clone(), choice.clone(), update.clone(), id.to_string());
        b.connect_toggled(move |b| {
            if !b.is_active() {
                return;
            }
            show_tab(&id);
            // Initials and emoji show at once on their colour.
            let mut c = choice.borrow_mut();
            let changed = match id.as_str() {
                "initials" if c.kind != Kind::Initials => {
                    c.kind = Kind::Initials;
                    true
                }
                "emoji" if !matches!(c.kind, Kind::Emoji(_)) => {
                    c.kind = Kind::Emoji("😺".into());
                    true
                }
                _ => false,
            };
            drop(c);
            if changed {
                update();
            }
        });
    }
    let start = match choice.borrow().kind {
        Kind::Face(_) => "pictures",
        Kind::Emoji(_) => "emoji",
        Kind::Initials => "initials",
        Kind::Photo => "photo",
    };
    for (id, b) in &tab_buttons {
        if *id == start {
            b.set_active(true);
        }
    }
    show_tab(start);

    let content = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(18).margin_start(18).margin_end(18).margin_top(6).margin_bottom(24).build();
    content.append(&preview);
    content.append(&tabs);
    content.append(&colour_box);
    content.append(&stack);
    let clamp = adw::Clamp::builder().maximum_size(500).child(&content).build();
    let scroller = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).child(&clamp).build();
    let tv = adw::ToolbarView::new();
    tv.add_top_bar(&header);
    tv.set_content(Some(&scroller));
    dialog.set_child(Some(&tv));

    {
        let d = dialog.clone();
        cancel.connect_clicked(move |_| {
            d.close();
        });
    }
    {
        let (d, choice, result) = (dialog.clone(), choice.clone(), result.clone());
        let done = Rc::new(done);
        save.connect_clicked(move |_| {
            if let Some(t) = result.borrow().clone() {
                done(choice.borrow().clone(), t);
            }
            d.close();
        });
    }
    {
        let update = update.clone();
        dialog.connect_map(move |_| {
            let update = update.clone();
            glib::idle_add_local_once(move || update());
        });
    }
    dialog.present(Some(parent));
}

fn label_caption(text: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.add_css_class("dim-label");
    l.add_css_class("caption-heading");
    l
}

fn icon(name: &str) -> gtk::Image {
    gtk::Image::from_icon_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_and_text_chunks() {
        assert_eq!(crc32(b"IEND"), 0xae42_6082);
        // A 1×1 PNG: signature, IHDR, IDAT, IEND.
        let png: Vec<u8> = [
            &b"\x89PNG\r\n\x1a\n"[..],
            &[0, 0, 0, 13], b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0], &[0x1f, 0x15, 0xc4, 0x89],
            &[0, 0, 0, 0], b"IEND", &[0xae, 0x42, 0x60, 0x82],
        ]
        .concat();
        let out = with_text(&png, &[("man-avatar", "emoji:3:1f43c")]);
        let at = 33;
        assert_eq!(&out[at + 4..at + 8], b"tEXt");
        let len = u32::from_be_bytes(out[at..at + 4].try_into().unwrap()) as usize;
        assert_eq!(&out[at + 8..at + 8 + len], b"man-avatar\0emoji:3:1f43c");
        let crc = u32::from_be_bytes(out[at + 8 + len..at + 12 + len].try_into().unwrap());
        assert_eq!(crc, crc32(&out[at + 4..at + 8 + len]));
        assert_eq!(&out[at + 12 + len..], &png[at..]);
    }

    #[test]
    fn initials_and_hash() {
        assert_eq!(initials_of("Kristi Trnka"), "KT");
        assert_eq!(initials_of("ann"), "A");
        assert_eq!(initials_of("  "), "");
        // g_str_hash("a") = 5381 * 33 + 97
        assert_eq!(str_hash("a"), 177_670);
    }
}
