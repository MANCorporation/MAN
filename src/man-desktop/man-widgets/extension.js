// MAN Widgets: a floating sidebar of MAN's liquid glass, in line with the MAN Bar, and
// widgets in it or anywhere on the desktop, each of the same glass (glass.js).
//
// The widgets themselves are small web pages drawn by man-widgets-host (src/man-widgets),
// a separate program: nothing a widget does runs inside the desktop. This part starts the
// host, puts its windows on the desktop layer (under every app window, not in the window
// list or the Activities view), draws the sidebar, and does the dragging: into the
// sidebar, out of it, up and down in it.
//
// com.man.Widgets on the session bus is how the host and MAN's widget gallery talk to it.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as BackgroundMenu from 'resource:///org/gnome/shell/ui/backgroundMenu.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import {Extension, InjectionManager} from 'resource:///org/gnome/shell/extensions/extension.js';

import {Glass} from './glass.js';

const HOST = '/usr/libexec/man/man-widgets-host';
const LOCALES = '/usr/share/man-widgets/locales';
const TITLE = 'man-widget:';
const PAGE = 188;       // a widget in the sidebar
const PAD = 8;          // around them; also the space between them
const WIDTH = PAGE + 2 * PAD;
const HEAD = 44;        // the row of buttons
// As the MAN Bar floats (man-bar/stylesheet.css): 10 px from the sides, 8 px above and
// below, corners of 20 px. The widgets in it have 12: the corners share a centre.
const SIDE = 10;
const EDGE = 8;
const RADIUS = 20;
const SLIDE = 260;

const IFACE = `<node><interface name="com.man.Widgets">
  <method name="GetState"><arg type="s" direction="out"/></method>
  <method name="Add"><arg type="s" name="widget" direction="in"/><arg type="s" name="id" direction="out"/></method>
  <method name="Remove"><arg type="s" name="id" direction="in"/></method>
  <method name="RemoveAllOf"><arg type="s" name="widget" direction="in"/></method>
  <method name="SetPlace"><arg type="s" name="id" direction="in"/><arg type="s" name="place" direction="in"/></method>
  <method name="StartDrag"><arg type="s" name="id" direction="in"/></method>
  <method name="SetGlass"><arg type="s" name="id" direction="in"/><arg type="s" name="shape" direction="in"/></method>
  <method name="Reload"><arg type="s" name="widget" direction="in"/></method>
  <signal name="StateChanged"><arg type="s" name="state"/></signal>
  <signal name="ReloadRequested"><arg type="s" name="widget"/></signal>
</interface></node>`;

// The first set, for accounts that never had widgets.
const FIRST = ['com.man.widget.clock', 'com.man.widget.weather', 'com.man.widget.calendar', 'com.man.widget.music'];

let words = null;
/// MAN Widgets' own words in the user's language (JSON files, shared with the host).
function t(text) {
    if (!words) {
        words = {};
        for (const name of GLib.get_language_names()) {
            const lang = name.split('.')[0];
            if (lang === 'C' || lang.startsWith('en'))
                break;
            try {
                const [ok, bytes] = GLib.file_get_contents(`${LOCALES}/${lang}.json`);
                if (ok) {
                    words = JSON.parse(new TextDecoder().decode(bytes));
                    break;
                }
            } catch {
            }
        }
    }
    return words[text] ?? text;
}

export default class ManWidgets extends Extension {
    enable() {
        this._settings = new Gio.Settings({schema_id: 'com.man.desktop.widgets'});
        this._windows = new Map();   // widget id → Meta.Window
        this._sizes = new Map();     // widget id → last height in the sidebar
        this._shapes = new Map();    // widget id → its glass [x, y, width, height, radius] in its window
        this._panes = new Map();     // widget id → Glass behind it
        this._page = 0;
        this._pages = 1;
        // First: loading turns the sidebar off where there are no widgets.
        this._load();
        this._shown = this._settings.get_boolean('show-sidebar');

        this._leaving = false;
        this._buildSidebar();
        this._settings.connectObject('changed', (_s, key) => {
            if (key === 'layout')
                return;
            if (key === 'show-sidebar')
                return this._showSidebar(this._settings.get_boolean(key));
            this._place();
            this._changed();
        }, this);
        Main.layoutManager.connectObject('monitors-changed', () => {
            this._glass?.forget();
            for (const pane of this._panes.values())
                pane.forget();
            this._place();
        }, this);
        global.display.connectObject(
            'workareas-changed', () => this._queuePlace(),
            'window-created', (_d, window) => this._adopt(window), this);
        Main.uiGroup.connectObject('notify::style-class', () => this._style(), this);
        // Logging out takes the desktop apart piece by piece: stay out of it.
        this._sidebar.connect('destroy', () => (this._leaving = true));
        global.connectObject('shutdown', () => (this._leaving = true), this);
        Main.uiGroup.connectObject('destroy', () => (this._leaving = true), this);
        this._desktopMenu();

        this._dbus = Gio.DBusExportedObject.wrapJSObject(IFACE, this);
        this._dbus.export(Gio.DBus.session, '/com/man/Widgets');
        this._name = Gio.bus_own_name_on_connection(Gio.DBus.session, 'com.man.Widgets',
            Gio.BusNameOwnerFlags.NONE, null, null);
        this._crashes = [];
        this._syncHost();
        this._place();
    }

    disable() {
        this._endDrag(false);
        for (const key of ['_placeId', '_restartId', '_turnId']) {
            if (this[key])
                GLib.source_remove(this[key]);
            this[key] = 0;
        }
        this._stopHost();
        this._dbus.unexport();
        Gio.bus_unown_name(this._name);
        this._settings.disconnectObject(this);
        Main.layoutManager.disconnectObject(this);
        global.display.disconnectObject(this);
        global.disconnectObject(this);
        Main.uiGroup.disconnectObject(this);
        for (const [id, window] of this._windows) {
            this._dropPane(id);
            window.get_compositor_private()?.disconnectObject(this);
            window.disconnectObject(this);
        }
        this._windows.clear();
        this._injections.clear();
        this._injections = null;
        this._glass?.destroy();
        this._glass = null;
        this._strut?.destroy();
        this._strut = null;
        this._sidebar.destroy();
        this._sidebar = this._settings = this._dbus = null;
        words = null;
    }

    // ── what is where ──

    _load() {
        const text = this._settings.get_string('layout');
        let list = null;
        try {
            list = JSON.parse(text);
        } catch {
        }
        if (Array.isArray(list)) {
            this._items = list.filter(i => typeof i?.id === 'string' && typeof i?.widget === 'string');
        } else {
            // The live session and small computers start without widgets.
            const small = GLib.get_user_name() === 'MANInstaller' || this._memoryGiB() < 3.5;
            this._items = small ? [] : FIRST.map(widget => ({id: this._newId(), widget, place: 'sidebar'}));
            if (small)
                this._settings.set_boolean('show-sidebar', false);
            else
                this._save();
        }
    }

    _memoryGiB() {
        try {
            const [, bytes] = GLib.file_get_contents('/proc/meminfo');
            return Number(/MemTotal:\s+(\d+)/.exec(new TextDecoder().decode(bytes))[1]) / 1048576;
        } catch {
            return 8;
        }
    }

    _newId() {
        return GLib.uuid_string_random().slice(0, 8);
    }

    _save() {
        this._settings.set_string('layout', JSON.stringify(
            this._items.map(({id, widget, place, x, y}) => ({id, widget, place, x, y}))));
    }

    _item(id) {
        return this._items.find(i => i.id === id);
    }

    _state() {
        const sidebar = this._shown;
        return JSON.stringify({
            sidebar,
            width: PAGE + 24,       // what man-widgets-host counts from
            glass: this._glassOn(),
            instances: this._items.map(i => ({
                id: i.id, widget: i.widget, place: i.place,
                hidden: i.place === 'sidebar' && (!sidebar || i.page !== this._page && i.page !== undefined),
            })),
        });
    }

    /// Tells the host (and the gallery) and starts or stops the host as needed.
    _changed() {
        const state = this._state();
        if (state !== this._lastState) {
            this._lastState = state;
            this._dbus?.emit_signal('StateChanged', new GLib.Variant('(s)', [state]));
        }
        this._syncHost();
    }

    // ── the bus ──

    GetState() {
        return this._state();
    }

    Add(widget) {
        const item = {id: this._newId(), widget,
            place: this._settings.get_boolean('show-sidebar') ? 'sidebar' : 'desktop'};
        if (item.place === 'desktop') {
            const area = Main.layoutManager.getWorkAreaForMonitor(Main.layoutManager.primaryIndex);
            const n = this._items.filter(i => i.place === 'desktop').length % 8;
            item.x = area.x + 60 + n * 40;
            item.y = area.y + 60 + n * 40;
        }
        this._items.push(item);
        this._layoutPages();
        if (item.place === 'sidebar')
            this._page = item.page;
        this._save();
        this._place();
        this._changed();
        return item.id;
    }

    Remove(id) {
        this._items = this._items.filter(i => i.id !== id);
        this._sizes.delete(id);
        this._shapes.delete(id);
        this._save();
        this._place();
        this._changed();
    }

    RemoveAllOf(widget) {
        for (const item of this._items.filter(i => i.widget === widget))
            this.Remove(item.id);
    }

    SetPlace(id, place) {
        const item = this._item(id);
        if (!item || !['sidebar', 'desktop'].includes(place) || item.place === place)
            return;
        const rect = this._windows.get(id)?.get_frame_rect();
        item.place = place;
        if (place === 'desktop') {
            const left = this._settings.get_string('sidebar-side') === 'left';
            const box = this._box();
            item.x = left ? box.x + box.width + 40 : box.x - 340;
            item.y = rect?.y ?? box.y + 60;
            // Not exactly on top of another one: a step aside, like new windows.
            const taken = () => this._items.some(i => i !== item && i.place === 'desktop' &&
                Math.abs(i.x - item.x) < 24 && Math.abs(i.y - item.y) < 24);
            for (let n = 0; n < 12 && taken(); n++) {
                item.x += left ? 40 : -40;
                item.y += 40;
            }
        } else if (!this._settings.get_boolean('show-sidebar')) {
            this._settings.set_boolean('show-sidebar', true);
        }
        this._save();
        this._place();
        this._changed();
    }

    /// The page says which part of it is glass (host/api.js): [x, y, width, height, radius].
    SetGlass(id, shape) {
        let box = null;
        try {
            box = JSON.parse(shape);
        } catch {
        }
        if (Array.isArray(box) && box.length === 5 && box.every(n => Number.isFinite(n) && n >= 0 && n < 4000))
            this._shapes.set(id, box);
        else
            this._shapes.delete(id);
        this._syncPane(id);
    }

    Reload(widget) {
        this._dbus.emit_signal('ReloadRequested', new GLib.Variant('(s)', [widget]));
    }

    // ── the host ──

    _syncHost() {
        if (this._items.length && !this._client && !this._restartId)
            this._startHost();
        else if (!this._items.length && this._client)
            this._stopHost();
    }

    _startHost() {
        if (!GLib.file_test(HOST, GLib.FileTest.IS_EXECUTABLE))
            return;
        try {
            const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.NONE});
            // Started this way, the host's windows can be told from any other program's.
            this._client = Meta.WaylandClient.new_subprocess(global.context, launcher, [HOST]);
        } catch (e) {
            console.warn(`MAN Widgets: ${e.message}`);
            return;
        }
        const client = this._client;
        client.get_subprocess().wait_async(null, () => {
            if (this._client !== client)
                return;
            this._client = null;
            // It ended by itself: again, but not for ever.
            const now = GLib.get_monotonic_time() / 1e6;
            this._crashes = this._crashes.filter(at => now - at < 120);
            this._crashes.push(now);
            if (this._crashes.length > 4) {
                console.warn('MAN Widgets: the widgets keep stopping; not started again until the next login');
                return;
            }
            this._restartId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 2, () => {
                this._restartId = 0;
                this._syncHost();
                return GLib.SOURCE_REMOVE;
            });
        });
    }

    _stopHost() {
        const client = this._client;
        this._client = null;
        client?.get_subprocess()?.send_signal(15);
    }

    // ── its windows ──

    _adopt(window) {
        const client = this._client;
        let ours = false;
        try {
            ours = client?.owns_window(window) ?? false;
        } catch {
        }
        if (!ours)
            return;
        const take = () => {
            const title = window.get_title() ?? '';
            if (!title.startsWith(TITLE))
                return false;
            const id = title.slice(TITLE.length);
            window.set_type(Meta.WindowType.DESKTOP);
            window.hide_from_window_list();
            window.stick();
            this._windows.set(id, window);
            window.connectObject(
                'size-changed', () => this._queuePlace(),
                'shown', () => this._place(false),
                'unmanaged', () => {
                    window.disconnectObject(this);
                    if (this._drag?.window === window)
                        this._endDrag(false);
                    if (this._windows.get(id) === window) {
                        this._dropPane(id);
                        this._windows.delete(id);
                    }
                }, this);
            const actor = window.get_compositor_private();
            if (actor) {
                actor.opacity = 0;
                actor.ease({opacity: 255, duration: SLIDE, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
                // While it slides, the wallpaper in its glass stays where it is.
                actor.connectObject('notify::translation-x', () => this._syncPane(id),
                    'notify::translation-y', () => this._syncPane(id), this);
                window.connectObject('position-changed', () => this._syncPane(id), this);
            }
            this._place(false);
            return true;
        };
        if (!take()) {
            const watch = {};
            window.connectObject('notify::title', () => {
                if (take())
                    window.disconnectObject(watch);
            }, 'unmanaged', () => window.disconnectObject(watch), watch);
        }
    }

    _queuePlace() {
        this._placeId ||= GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
            this._placeId = 0;
            this._place();
            return GLib.SOURCE_REMOVE;
        });
    }

    _scale() {
        return St.ThemeContext.get_for_stage(global.stage).scale_factor;
    }

    /// The sidebar's rectangle: it floats, with its edge in line with the end of the bar.
    _box() {
        const layout = Main.layoutManager;
        const monitor = layout.primaryMonitor;
        const area = layout.getWorkAreaForMonitor(layout.primaryIndex);
        const scale = this._scale();
        const width = WIDTH * scale, side = SIDE * scale, edge = EDGE * scale;
        const left = this._settings.get_string('sidebar-side') === 'left';
        return {x: left ? monitor.x + side : monitor.x + monitor.width - width - side,
            y: area.y + edge, width, height: area.height - 2 * edge};
    }

    _height(item) {
        const window = this._windows.get(item.id);
        // Its real height once it is drawn in its sidebar size.
        if (window && this._drag?.id !== item.id) {
            const rect = window.get_frame_rect();
            if (rect.height > 1 && Math.abs(rect.width - PAGE * this._scale()) <= 2)
                this._sizes.set(item.id, rect.height);
        }
        return this._sizes.get(item.id) ?? 150 * this._scale();
    }

    /// Fills the sidebar page by page, in the order of the list.
    _layoutPages() {
        const scale = this._scale();
        const box = this._box();
        const top = box.y + HEAD * scale;
        const bottom = box.y + box.height - PAD * scale;
        let y = top, page = 0;
        for (const item of this._items) {
            if (item.place !== 'sidebar') {
                delete item.page;
                continue;
            }
            const height = this._height(item);
            if (y > top && y + height > bottom) {
                page++;
                y = top;
            }
            item.page = page;
            item.top = y;
            y += height + PAD * scale;
        }
        this._pages = page + 1;
        this._page = Math.min(this._page, page);
    }

    _place(animate = true) {
        if (!this._sidebar || this._leaving || !Main.layoutManager.primaryMonitor)
            return;
        const show = this._shown;
        const box = this._box();
        this._sidebar.set_position(box.x, box.y);
        this._sidebar.set_size(box.width, box.height);
        this._sidebar.visible = show;
        this._syncBackground(box);
        // Room for the sidebar next to maximized windows, if wanted: an invisible strip from
        // the edge (the sidebar itself floats and does not touch it).
        const reserve = show && this._settings.get_boolean('reserve-space');
        if (reserve && !this._strut) {
            this._strut = new St.Widget({reactive: false});
            this._placeStrut();
            Main.layoutManager.addChrome(this._strut, {affectsStruts: true});
        } else if (reserve) {
            this._placeStrut();
        } else {
            this._strut?.destroy();
            this._strut = null;
        }

        this._layoutPages();
        const paged = this._pages > 1;
        this._previous.visible = this._next.visible = paged;
        this._previous.reactive = this._page > 0;
        this._previous.opacity = this._page > 0 ? 255 : 90;
        this._next.reactive = this._page < this._pages - 1;
        this._next.opacity = this._page < this._pages - 1 ? 255 : 90;
        this._hint.visible = !this._items.some(i => i.place === 'sidebar');

        for (const item of this._items) {
            const window = this._windows.get(item.id);
            if (!window || this._drag?.id === item.id)
                continue;
            const rect = window.get_frame_rect();
            if (item.place === 'sidebar') {
                if (item.page === this._page)
                    this._move(window, box.x + Math.round((box.width - rect.width) / 2), Math.round(item.top), animate);
            } else {
                const [x, y] = this._beside(...this._onScreen(item.x ?? 100, item.y ?? 100, rect.width, rect.height),
                    rect.width, rect.height, show ? box : null);
                this._move(window, x, y, animate);
            }
            this._syncPane(item.id);
        }
        this._changed();
    }

    _placeStrut() {
        const monitor = Main.layoutManager.primaryMonitor;
        const width = (WIDTH + SIDE) * this._scale();
        const left = this._settings.get_string('sidebar-side') === 'left';
        this._strut.set_position(left ? monitor.x : monitor.x + monitor.width - width, monitor.y);
        this._strut.set_size(width, monitor.height);
    }

    /// Widgets stay reachable when a screen goes away or gets smaller; the saved place
    /// is kept, so they return with the screen.
    _onScreen(x, y, width, height) {
        const monitors = Main.layoutManager.monitors;
        const cx = x + width / 2, cy = y + height / 2;
        if (!monitors.some(m => cx >= m.x && cx < m.x + m.width && cy >= m.y && cy < m.y + m.height)) {
            const m = Main.layoutManager.primaryMonitor;
            x = Math.max(m.x, Math.min(x, m.x + m.width - width));
            y = Math.max(m.y, Math.min(y, m.y + m.height - height));
        }
        return [Math.round(x), Math.round(y)];
    }

    /// Not under the sidebar: next to it for as long as it is there.
    _beside(x, y, width, height, box) {
        if (!box || x + width <= box.x || x >= box.x + box.width || y + height <= box.y || y >= box.y + box.height)
            return [x, y];
        const gap = EDGE * this._scale();
        return [this._settings.get_string('sidebar-side') === 'left' ? box.x + box.width + gap : box.x - gap - width, y];
    }

    /// Moves a window at once and lets its picture slide there.
    _move(window, x, y, animate) {
        const rect = window.get_frame_rect();
        // No size yet: Mutter does not move it before it is shown.
        if (!rect.width || (rect.x === x && rect.y === y))
            return;
        window.move_frame(false, x, y);
        const actor = window.get_compositor_private();
        if (!actor || !animate)
            return;
        actor.remove_transition('translation-x');
        actor.remove_transition('translation-y');
        actor.translation_x += rect.x - x;
        actor.translation_y += rect.y - y;
        actor.ease({translation_x: 0, translation_y: 0, duration: SLIDE, mode: Clutter.AnimationMode.EASE_OUT_CUBIC});
    }

    // ── the sidebar ──

    _buildSidebar() {
        this._sidebar = new St.Widget({
            name: 'manSidebar', style_class: 'man-sidebar', reactive: true,
            layout_manager: new Clutter.BinLayout(),
        });
        // The glass (glass.js) goes under this tint, which has the bar's colour and rim.
        this._pane = new St.Widget({x_expand: true, y_expand: true, layout_manager: new Clutter.FixedLayout()});
        this._sidebar.add_child(this._pane);
        this._sidebar.add_child(new St.Widget({style_class: 'man-sidebar-tint', x_expand: true, y_expand: true}));
        const column = new St.BoxLayout({orientation: Clutter.Orientation.VERTICAL, x_expand: true, y_expand: true});
        const head = new St.BoxLayout({style_class: 'man-sidebar-head', x_expand: true});
        const button = (icon, name, action) => {
            const b = new St.Button({style_class: 'man-sidebar-button', can_focus: true, accessible_name: name,
                child: new St.Icon({icon_name: icon})});
            b.connect('clicked', action);
            return b;
        };
        head.add_child(button('list-add-symbolic', t('Add Widgets'), () => this._openGallery()));
        head.add_child(new St.Widget({x_expand: true}));
        this._previous = button('go-previous-symbolic', t('Previous'), () => this._turn(-1));
        this._next = button('go-next-symbolic', t('Next'), () => this._turn(1));
        head.add_child(this._previous);
        head.add_child(this._next);
        head.add_child(button('window-close-symbolic', t('Hide Sidebar'),
            () => this._settings.set_boolean('show-sidebar', false)));
        column.add_child(head);
        this._hint = new St.Label({style_class: 'man-sidebar-hint', text: t('Click + to add widgets, or drag one here.'),
            x_expand: true, y_expand: true, y_align: Clutter.ActorAlign.CENTER});
        this._hint.clutter_text.line_wrap = true;
        column.add_child(this._hint);
        this._sidebar.add_child(column);
        this._sidebar.connect('scroll-event', (_a, event) => {
            const direction = event.get_scroll_direction();
            if (direction === Clutter.ScrollDirection.UP)
                this._turn(-1);
            else if (direction === Clutter.ScrollDirection.DOWN)
                this._turn(1);
            return Clutter.EVENT_STOP;
        });
        // On the desktop, over the wallpaper: every window is in front of it.
        Main.layoutManager._backgroundGroup.add_child(this._sidebar);
        this._style();
    }

    _turn(by) {
        const page = Math.max(0, Math.min(this._pages - 1, this._page + by));
        if (page === this._page)
            return;
        // The page fades out, the next one fades in (_adopt).
        if (this._turnId)
            return;
        for (const item of this._items.filter(i => i.place === 'sidebar' && i.page === this._page))
            this._fade(this._windows.get(item.id)?.get_compositor_private());
        this._turnId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, SLIDE / 2, () => {
            this._turnId = 0;
            this._page = Math.min(page, this._pages - 1);
            this._place(false);
            return GLib.SOURCE_REMOVE;
        });
    }

    _fade(actor) {
        actor?.ease({opacity: 0, duration: SLIDE / 2, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
    }

    /// Slides in from its edge of the screen, and out.
    _showSidebar(show) {
        const away = (this._settings.get_string('sidebar-side') === 'left' ? -1 : 1) * 40 * this._scale();
        this._sidebar.remove_all_transitions();
        if (show) {
            this._shown = true;
            this._sidebar.set({opacity: 0, translation_x: away});
            this._place(false);
            this._sidebar.ease({opacity: 255, translation_x: 0, duration: SLIDE, mode: Clutter.AnimationMode.EASE_OUT_CUBIC});
            return;
        }
        for (const item of this._items.filter(i => i.place === 'sidebar'))
            this._fade(this._windows.get(item.id)?.get_compositor_private());
        this._sidebar.ease({opacity: 0, translation_x: away, duration: SLIDE, mode: Clutter.AnimationMode.EASE_IN_CUBIC,
            onStopped: () => {
                if (!this._settings || this._leaving || this._settings.get_boolean('show-sidebar'))
                    return;
                this._shown = false;
                this._place(false);
            }});
    }

    // ── the glass ──

    _glassOn() {
        // Logging out: the desktop is already gone while a last idle call asks.
        return !this._leaving && Main.uiGroup.has_style_class_name('man-glass');
    }

    _syncBackground(box) {
        if (!this._glassOn() || !this._sidebar.visible) {
            this._glass?.destroy();
            this._glass = null;
            return;
        }
        this._glass ??= new Glass(this._pane);
        this._glass.place({x: 0, y: 0, width: box.width, height: box.height, radius: RADIUS * this._scale(),
            screenX: box.x, screenY: box.y, monitor: Main.layoutManager.primaryIndex});
    }

    /// The glass behind a widget on the desktop: inside its window's actor, so it moves,
    /// grows and fades with it. In the sidebar the widget lies on the sidebar's glass.
    _syncPane(id) {
        if (this._leaving)
            return;
        const window = this._windows.get(id);
        const actor = window?.get_compositor_private();
        const shape = this._shapes.get(id);
        if (!actor || !shape || !this._glassOn() ||
            // Held, it keeps its glass until it is dropped into the sidebar.
            (this._item(id)?.place !== 'desktop' && this._drag?.id !== id)) {
            this._dropPane(id);
            return;
        }
        let pane = this._panes.get(id);
        if (!pane?.actor) {
            pane = new Glass(actor);
            this._panes.set(id, pane);
        }
        const scale = this._scale();
        const [x, y, width, height, radius] = shape.map(n => n * scale);
        const frame = window.get_frame_rect(), buffer = window.get_buffer_rect();
        // On which screen: a widget across two shows the wallpaper of the one with its middle.
        const cx = frame.x + frame.width / 2, cy = frame.y + frame.height / 2;
        const monitor = Main.layoutManager.monitors.findIndex(m =>
            cx >= m.x && cx < m.x + m.width && cy >= m.y && cy < m.y + m.height);
        pane.place({x: frame.x - buffer.x + x, y: frame.y - buffer.y + y, width, height, radius,
            screenX: frame.x + x + actor.translation_x, screenY: frame.y + y + actor.translation_y,
            monitor: monitor < 0 ? Main.layoutManager.primaryIndex : monitor});
    }

    _dropPane(id) {
        this._panes.get(id)?.destroy();
        this._panes.delete(id);
    }

    _style() {
        if (this._glassOn())
            this._sidebar.remove_style_class_name('no-glass');
        else
            this._sidebar.add_style_class_name('no-glass');
        this._queuePlace();
    }

    _openGallery() {
        try {
            const app = Shell.AppSystem.get_default().lookup_app('com.man.WidgetGallery.desktop');
            app?.activate();
        } catch (e) {
            console.warn(`MAN Widgets: ${e.message}`);
        }
    }

    /// Right click on the desktop: Add Widgets…, Show Sidebar.
    _desktopMenu() {
        this._injections = new InjectionManager();
        const self = this;
        this._injections.overrideMethod(BackgroundMenu.BackgroundMenu.prototype, 'open', original => function (...args) {
            self._fillMenu(this);
            original.apply(this, args);
        });
    }

    _fillMenu(menu) {
        for (const item of menu._manWidgetItems ?? [])
            item.destroy();
        const add = new PopupMenu.PopupMenuItem(t('Add Widgets…'));
        add.connect('activate', () => this._openGallery());
        const shown = this._settings.get_boolean('show-sidebar');
        const toggle = new PopupMenu.PopupMenuItem(shown ? t('Hide Sidebar') : t('Show Sidebar'));
        toggle.connect('activate', () => this._settings.set_boolean('show-sidebar', !shown));
        menu.addMenuItem(add, 0);
        menu.addMenuItem(toggle, 1);
        const line = new PopupMenu.PopupSeparatorMenuItem();
        menu.addMenuItem(line, 2);
        menu._manWidgetItems = [add, toggle, line];
    }

    // ── dragging ──

    /// The host noticed the pointer moving with its button held on a widget.
    StartDrag(id) {
        const item = this._item(id);
        const window = this._windows.get(id);
        const [px, py, mods] = global.get_pointer();
        if (!item || !window || this._drag || !(mods & Clutter.ModifierType.BUTTON1_MASK))
            return;
        const rect = window.get_frame_rect();
        this._drag = {id, item, window, px, py, dx: px - rect.x, dy: py - rect.y,
            fromX: rect.x, fromY: rect.y, from: item.place, order: this._items.map(i => i.id)};
        window.raise();
        const actor = window.get_compositor_private();
        actor?.set_pivot_point(0.5, 0.5);
        actor?.ease({scale_x: 1.04, scale_y: 1.04, opacity: 225, duration: 140, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
        // The pointer is only followed, never taken: a widget that does not hear its button being
        // let go keeps the pointer, and every later press goes to it instead of the others.
        const follow = new Clutter.Timeline({actor: global.stage, duration: 1000, repeat_count: -1});
        follow.connect('new-frame', () => {
            const drag = this._drag;
            const [x, y, now] = global.get_pointer();
            if (x !== drag.px || y !== drag.py) {
                drag.px = x;
                drag.py = y;
                this._dragTo(x, y);
            }
            if (!(now & Clutter.ModifierType.BUTTON1_MASK))
                this._endDrag(true);
        });
        this._drag.follow = follow;
        const escape = global.display.grab_accelerator('Escape', Meta.KeyBindingFlags.NONE);
        if (escape !== Meta.KeyBindingAction.NONE) {
            Main.wm.allowKeybinding(Meta.external_binding_name_for_action(escape), Shell.ActionMode.ALL);
            this._drag.escape = escape;
            this._drag.pressed = global.display.connect('accelerator-activated', (_d, action) => {
                if (action === escape)
                    this._endDrag(false);
            });
        }
        follow.start();
    }

    _dragTo(px, py) {
        const {item, window} = this._drag;
        const rect = window.get_frame_rect();
        window.move_frame(false, Math.round(px - this._drag.dx), Math.round(py - this._drag.dy));
        const box = this._box();
        const over = this._sidebar.visible && px >= box.x && px < box.x + box.width &&
            py >= box.y && py < box.y + box.height;
        if (over)
            this._sidebar.add_style_class_name('drop');
        else
            this._sidebar.remove_style_class_name('drop');
        // The others make room where it would land.
        const middle = py - this._drag.dy + rect.height / 2;
        this._items = this._items.filter(i => i !== item);
        if (over) {
            let at = this._items.findIndex(i => i.place === 'sidebar' && i.page === this._page &&
                middle < i.top + this._height(i) / 2);
            if (at < 0) {
                const last = this._items.findLastIndex(i => i.place === 'sidebar' && i.page <= this._page);
                at = last + 1;
            }
            this._items.splice(at, 0, item);
            item.place = 'sidebar';
        } else {
            this._items.push(item);
            item.place = 'desktop';
            item.x = Math.round(px - this._drag.dx);
            item.y = Math.round(py - this._drag.dy);
        }
        // Its size changes between sidebar and desktop: keep the pointer on it.
        this._drag.dx = Math.min(this._drag.dx, Math.max(24, rect.width - 12));
        this._drag.dy = Math.min(this._drag.dy, Math.max(24, rect.height - 12));
        this._place();
    }

    _endDrag(keep) {
        const drag = this._drag;
        if (!drag)
            return;
        this._drag = null;
        drag.follow.stop();
        if (drag.pressed) {
            global.display.disconnect(drag.pressed);
            global.display.ungrab_accelerator(drag.escape);
        }
        this._sidebar.remove_style_class_name('drop');
        const actor = drag.window.get_compositor_private();
        actor?.ease({scale_x: 1, scale_y: 1, opacity: 255, duration: 180, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
        if (!keep) {
            drag.item.place = drag.from;
            drag.item.x = drag.fromX;
            drag.item.y = drag.fromY;
            this._items.sort((a, b) => drag.order.indexOf(a.id) - drag.order.indexOf(b.id));
        } else if (drag.item.place === 'desktop') {
            // Dropped half behind the bar or off the screen: back to where all of it shows.
            const rect = drag.window.get_frame_rect();
            const area = Main.layoutManager.getWorkAreaForMonitor(drag.window.get_monitor());
            // With the same space around it as the bar and the sidebar have.
            const side = SIDE * this._scale(), edge = EDGE * this._scale();
            drag.item.x = Math.max(area.x + side, Math.min(drag.item.x, area.x + area.width - rect.width - side));
            drag.item.y = Math.max(area.y + edge, Math.min(drag.item.y, area.y + area.height - rect.height - edge));
        }
        this._save();
        this._place();
    }
}
