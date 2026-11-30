// MAN Glass: MAN's glass look, like Aero on Windows: on by itself only on computers
// that are fast enough (man-glass-check writes /var/lib/man/glass-capable at start-up),
// and Settings → Appearance → Glass Effects turns it on or off by hand.
//
// With glass on:
//  - the desktop's surfaces (top bar, menus, Quick Settings, notifications, calendar,
//    volume pop-ups, switchers, dialogs, app folders, the dock) are tinted glass with a
//    light rim and the live blur of MAN Blur behind them (stylesheet.css, .man-glass);
//  - windows of libadwaita apps are see-through with the blur behind them: their colours
//    get transparency in ~/.config/gtk-4.0/gtk.css (a block marked as MAN's, the rest of
//    the file is left alone). MAN Blur blurs behind every window except programs known
//    to draw solid ones (/var/lib/man/glass-opaque-apps), so no see-through window is
//    ever left without its blur;
//  - windows open and close with a softer, longer motion.
// With glass off, MAN Blur is switched off too: nothing is blurred, nothing costs time.
// Apps read gtk.css only when they start: a window opened while glass was on stays
// see-through until it closes, so MAN Blur keeps running until the last such window is
// gone (or the next login).
// The Activities view and its dash are never restyled: they stay exactly as GNOME's.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const BLUR_UUID = 'man-blur@man.invalid';
const CAPABLE = '/var/lib/man/glass-capable';
const OPAQUE_APPS = '/var/lib/man/glass-opaque-apps';
const CSS_BEGIN = '/* MAN Glass: begin. Made by MAN (Settings → Appearance → Glass Effects); edits here are replaced. */';
const CSS_END = '/* MAN Glass: end */';

// The see-through colours for libadwaita apps (their own colours, with transparency).
// Content stays mostly solid so text reads well; title bars and sidebars are clearer.
const WINDOW_CSS = `${CSS_BEGIN}
:root {
  --window-bg-color: rgb(250 250 251 / 84%);
  --view-bg-color: rgb(255 255 255 / 78%);
  --headerbar-bg-color: rgb(255 255 255 / 50%);
  --headerbar-backdrop-color: rgb(250 250 251 / 55%);
  --sidebar-bg-color: rgb(240 240 243 / 45%);
  --sidebar-backdrop-color: rgb(242 242 244 / 50%);
  --secondary-sidebar-bg-color: rgb(243 243 245 / 45%);
  --card-bg-color: rgb(255 255 255 / 62%);
  --thumbnail-bg-color: rgb(255 255 255 / 70%);
}
@media (prefers-color-scheme: dark) {
  :root {
    --window-bg-color: rgb(34 34 38 / 72%);
    --view-bg-color: rgb(29 29 32 / 66%);
    --headerbar-bg-color: rgb(46 46 50 / 45%);
    --headerbar-backdrop-color: rgb(34 34 38 / 55%);
    --sidebar-bg-color: rgb(46 46 50 / 40%);
    --sidebar-backdrop-color: rgb(40 40 44 / 50%);
    --secondary-sidebar-bg-color: rgb(40 40 44 / 45%);
    --card-bg-color: rgb(255 255 255 / 7%);
    --thumbnail-bg-color: rgb(56 56 60 / 70%);
  }
}
${CSS_END}
`;

function readLines(path) {
    try {
        const [ok, bytes] = GLib.file_get_contents(path);
        return ok ? new TextDecoder().decode(bytes).split('\n').map(l => l.trim()).filter(l => l) : [];
    } catch {
        return [];
    }
}

export default class ManGlass extends Extension {
    enable() {
        this._settings = this.getSettings();
        this._interface = new Gio.Settings({schema_id: 'org.gnome.desktop.interface'});
        this._settings.connectObject('changed', () => this._apply(), this);
        this._interface.connectObject(
            'changed::color-scheme', () => this._updateScheme(),
            'changed::enable-animations', () => this._apply(),
            this);
        this._animated = new Set();
        // Windows that read the see-through colours (opened while they were in gtk.css).
        this._glassWindows = new Set();
        this._cssOn = this._cssPresent();
        global.display.connectObject('window-created', (_d, win) => this._track(win), this);
        for (const actor of global.get_window_actors())
            this._track(actor.meta_window);
        this._apply();
    }

    _track(win) {
        if (!this._cssOn || !win || this._glassWindows.has(win))
            return;
        this._glassWindows.add(win);
        win.connectObject('unmanaged', () => {
            this._glassWindows.delete(win);
            if (this._lingering && this._glassWindows.size === 0)
                this._apply();
        }, this);
    }

    disable() {
        this._settings.disconnectObject(this);
        this._interface.disconnectObject(this);
        global.display.disconnectObject(this);
        for (const win of this._glassWindows)
            win.disconnectObject(this);
        this._glassWindows = null;
        for (const c of ['man-glass', 'man-glass-off', 'man-glass-light'])
            Main.uiGroup.remove_style_class_name(c);
        this._setAnimations(false);
        // The window colours stay as they are while the screen is locked (the Shell
        // disables extensions then); only a real "off" removes them.
        this._settings = null;
        this._interface = null;
    }

    /// Glass on? Settings' choice, or for "auto" what man-glass-check found.
    _active() {
        const mode = this._settings.get_string('mode');
        if (mode === 'on')
            return true;
        if (mode === 'off')
            return false;
        return readLines(CAPABLE)[0] === 'yes';
    }

    _apply() {
        const on = this._active();
        const see = on && this._settings.get_boolean('see-through-windows');
        this._setWindows(see);
        // Off, but see-through windows still open: their blur stays until they close.
        this._lingering = !on && this._glassWindows.size > 0;
        this._setBlur(on || this._lingering);
        this._setDesktop(on);
        this._setAnimations(on && this._settings.get_boolean('animations') &&
            this._interface.get_boolean('enable-animations'));
    }

    // ── the desktop ──

    _setDesktop(on) {
        if (on) {
            Main.uiGroup.add_style_class_name('man-glass');
            Main.uiGroup.remove_style_class_name('man-glass-off');
        } else {
            Main.uiGroup.remove_style_class_name('man-glass');
            if (this._settings)
                Main.uiGroup.add_style_class_name('man-glass-off');
            else
                Main.uiGroup.remove_style_class_name('man-glass-off');
        }
        this._updateScheme();
    }

    _updateScheme() {
        const glass = Main.uiGroup.has_style_class_name('man-glass');
        const light = this._interface?.get_string('color-scheme') === 'prefer-light';
        if (glass && light)
            Main.uiGroup.add_style_class_name('man-glass-light');
        else
            Main.uiGroup.remove_style_class_name('man-glass-light');
    }

    /// MAN Blur: running only with glass on, and then also behind the windows of
    /// libadwaita apps.
    _setBlur(on) {
        const manager = Main.extensionManager;
        const enabled = global.settings.get_strv('enabled-extensions').includes(BLUR_UUID);
        if (on) {
            this._configureApplicationBlur();
            if (!enabled)
                manager.enableExtension(BLUR_UUID);
        } else if (enabled) {
            manager.disableExtension(BLUR_UUID);
        }
    }

    _configureApplicationBlur() {
        let apps;
        try {
            apps = new Gio.Settings({schema_id: 'com.man.desktop.blur.applications'});
        } catch {
            return;
        }
        const see = this._cssOn || this._glassWindows.size > 0;
        const set = (key, value) => {
            if (!apps.get_value(key).equal(value))
                apps.set_value(key, value);
        };
        set('blur', new GLib.Variant('b', see));
        set('enable-all', new GLib.Variant('b', true));
        set('blacklist', new GLib.Variant('as', ['Plank', 'Conky', ...readLines(OPAQUE_APPS)]));
        // The windows are see-through by their own colours: their text stays solid.
        set('opacity', new GLib.Variant('i', 255));
        set('dynamic-opacity', new GLib.Variant('b', false));
        set('static-blur', new GLib.Variant('b', false));
        set('blur-on-overview', new GLib.Variant('b', false));
        set('unblur-when-fullscreen', new GLib.Variant('b', true));
    }

    // ── app windows ──

    _cssPath() {
        return GLib.build_filenamev([GLib.get_user_config_dir(), 'gtk-4.0', 'gtk.css']);
    }

    _cssPresent() {
        try {
            const [ok, bytes] = GLib.file_get_contents(this._cssPath());
            return ok && new TextDecoder().decode(bytes).includes(CSS_BEGIN);
        } catch {
            return false;
        }
    }

    _setWindows(on) {
        this._cssOn = on;
        const dir = GLib.build_filenamev([GLib.get_user_config_dir(), 'gtk-4.0']);
        const path = GLib.build_filenamev([dir, 'gtk.css']);
        let text = '';
        try {
            const [ok, bytes] = GLib.file_get_contents(path);
            if (ok)
                text = new TextDecoder().decode(bytes);
        } catch {
        }
        const begin = text.indexOf(CSS_BEGIN);
        const end = text.indexOf(CSS_END);
        let rest = text;
        if (begin >= 0 && end > begin)
            rest = text.slice(0, begin) + text.slice(end + CSS_END.length).replace(/^\n/, '');
        const wanted = on ? WINDOW_CSS + rest : rest;
        if (wanted === text)
            return;
        try {
            GLib.mkdir_with_parents(dir, 0o755);
            GLib.file_set_contents(path, wanted);
        } catch (e) {
            console.warn(`MAN Glass: ${path}: ${e.message}`);
        }
    }

    // ── animations ──
    //
    // The Shell animates windows in its own handlers (connected before any extension)
    // with fixed times. MAN changes what those handlers ask for: each window's actor
    // gets its own ease(), which adjusts the opening and closing motion and then does
    // what the Shell asked.

    _setAnimations(on) {
        if (on === Boolean(this._mapId))
            return;
        if (on) {
            this._mapId = global.window_manager.connect('map', (_wm, actor) => this._animate(actor));
            for (const actor of global.get_window_actors())
                this._animate(actor);
        } else {
            global.window_manager.disconnect(this._mapId);
            this._mapId = 0;
            for (const actor of this._animated) {
                delete actor.ease;
                actor.disconnectObject(this);
            }
            this._animated.clear();
        }
    }

    _animate(actor) {
        if (this._animated.has(actor))
            return;
        this._animated.add(actor);
        const wm = Main.wm;
        const original = Clutter.Actor.prototype.ease;
        const normal = () => actor.meta_window?.get_window_type() === Meta.WindowType.NORMAL;
        actor.ease = function (params) {
            if (normal() && wm._mapping?.has(this) && params.opacity === 255) {
                // Opening: from slightly smaller, centred, with a soft landing.
                this.set_pivot_point(0.5, 0.5);
                this.scale_x = this.scale_y = 0.9;
                params = {...params, duration: 320, mode: Clutter.AnimationMode.EASE_OUT_QUINT};
            } else if (normal() && wm._destroying?.has(this) && params.opacity === 0) {
                // Closing: shrinks a little and fades, quickly.
                params = {...params, scale_x: 0.92, scale_y: 0.92, duration: 220,
                    mode: Clutter.AnimationMode.EASE_OUT_CUBIC};
            }
            return original.call(this, params);
        };
        actor.connectObject('destroy', () => this._animated.delete(actor), this);
    }
}
