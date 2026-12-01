// MAN Glass: MAN's glass look, like Aero on Windows: on by itself only on computers
// that are fast enough (man-glass-check writes /var/lib/man/glass-capable at start-up),
// and Settings → Appearance → Glass Effects turns it on or off by hand.
//
// With glass on:
//  - the desktop's surfaces (top bar, menus, Quick Settings, notifications, calendar,
//    volume pop-ups, switchers, dialogs, app folders, the dock) are tinted glass with a
//    light rim and the live blur of MAN Blur behind them (stylesheet.css, .man-glass);
//  - in libadwaita apps, buttons, title-bar buttons and switches are Liquid Glass
//    controls (a block in ~/.config/gtk-4.0/gtk.css marked as MAN's; the rest of the
//    file is left alone). Windows stay solid. As an option (see-through-windows, off by
//    default) the windows' colours get transparency too, and MAN Blur blurs behind
//    every window except programs known to draw solid ones
//    (/var/lib/man/glass-opaque-apps), so no see-through window is left without blur;
//  - windows open and close with a softer, longer motion.
// With glass off, MAN Blur is switched off too: nothing is blurred, nothing costs time.
// Apps read gtk.css only when they start: a window opened while see-through windows were
// on stays see-through until it closes, so MAN Blur keeps running until the last such window is
// gone (or the next login).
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
// Inside apps (libadwaita): Liquid Glass controls — buttons, title-bar buttons and
// switches are glossy glass capsules with a bright rim and a shine; windows stay solid.
const CONTROLS_CSS = `
:root {
  --man-glass-fill: rgb(255 255 255 / 96%);
  --man-glass-hover: rgb(246 247 250 / 100%);
  --man-glass-active: rgb(232 234 240 / 100%);
  --man-glass-shine-top: rgb(255 255 255 / 60%);
  --man-glass-shine-bottom: rgb(255 255 255 / 0%);
  --man-glass-edge: rgb(0 0 0 / 7%);
  --man-glass-rim: rgb(255 255 255 / 100%);
  --man-glass-inner: rgb(255 255 255 / 85%);
  --man-glass-drop: rgb(0 0 0 / 10%);
}
/* Buttons in title bars: round white capsules, a little larger, dark icons. */
headerbar button.image-button:not(.suggested-action):not(.destructive-action),
headerbar menubutton > button, headerbar splitbutton > button {
  min-width: 34px;
  min-height: 34px;
  border-radius: 999px;
}
@media (prefers-color-scheme: dark) {
  :root {
    --man-glass-fill: rgb(255 255 255 / 9%);
    --man-glass-hover: rgb(255 255 255 / 15%);
    --man-glass-active: rgb(255 255 255 / 6%);
    --man-glass-shine-top: rgb(255 255 255 / 17%);
    --man-glass-shine-bottom: rgb(255 255 255 / 2%);
    --man-glass-edge: rgb(255 255 255 / 9%);
    --man-glass-rim: rgb(255 255 255 / 30%);
    --man-glass-inner: rgb(255 255 255 / 20%);
    --man-glass-drop: rgb(0 0 0 / 35%);
  }
}
/* Buttons with text or an icon (also the flat ones in title bars and toolbars: macOS 26
   puts them in glass capsules). Not the window controls, not colour or picture buttons. */
button.text-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link),
button.image-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link),
button.image-text-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link),
headerbar button.text-button:not(.suggested-action):not(.destructive-action):not(.titlebutton),
headerbar button.image-button:not(.suggested-action):not(.destructive-action):not(.titlebutton),
headerbar button.image-text-button:not(.suggested-action):not(.destructive-action):not(.titlebutton),
.toolbar button.text-button:not(.suggested-action):not(.destructive-action),
.toolbar button.image-button:not(.suggested-action):not(.destructive-action),
.toolbar button.image-text-button:not(.suggested-action):not(.destructive-action),
splitbutton > button,
splitbutton > menubutton > button,
menubutton:not(.flat) > button,
dropdown > button,
combobox > box > button {
  background-color: var(--man-glass-fill);
  background-image: linear-gradient(to bottom, var(--man-glass-shine-top), var(--man-glass-shine-bottom) 55%, transparent);
  border: 1px solid var(--man-glass-edge);
  border-top-color: var(--man-glass-rim);
  box-shadow: inset 0 1px 0 var(--man-glass-inner), 0 1px 3px var(--man-glass-drop);
}
button.text-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link):hover,
button.image-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link):hover,
button.image-text-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link):hover,
headerbar button.text-button:not(.suggested-action):not(.destructive-action):not(.titlebutton):hover,
headerbar button.image-button:not(.suggested-action):not(.destructive-action):not(.titlebutton):hover,
headerbar button.image-text-button:not(.suggested-action):not(.destructive-action):not(.titlebutton):hover,
.toolbar button.text-button:not(.suggested-action):not(.destructive-action):hover,
.toolbar button.image-button:not(.suggested-action):not(.destructive-action):hover,
.toolbar button.image-text-button:not(.suggested-action):not(.destructive-action):hover,
splitbutton > button:hover,
menubutton:not(.flat) > button:hover,
dropdown > button:hover {
  background-color: var(--man-glass-hover);
}
button.text-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link):active,
button.image-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link):active,
button.image-text-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link):active,
headerbar button.text-button:not(.suggested-action):not(.destructive-action):not(.titlebutton):active,
headerbar button.image-button:not(.suggested-action):not(.destructive-action):not(.titlebutton):active,
headerbar button.image-text-button:not(.suggested-action):not(.destructive-action):not(.titlebutton):active {
  background-color: var(--man-glass-active);
  background-image: none;
  box-shadow: inset 0 1px 2px var(--man-glass-drop);
}
windowcontrols button, list button, row button.flat, entry button, searchbar button.close {
  background-image: none;
  box-shadow: none;
}
/* Switched-on toggle buttons (e.g. the days of a Focus schedule): solid accent. */
button.toggle:checked, button.text-button:checked, button.circular:checked {
  background-color: var(--accent-bg-color);
  background-image: none;
  color: var(--accent-fg-color);
  border-color: transparent;
}
/* Coloured buttons keep their colour, under a glass shine. */
button.suggested-action, button.destructive-action {
  background-image: linear-gradient(to bottom, rgb(255 255 255 / 34%), rgb(255 255 255 / 6%) 55%, transparent);
  border: 1px solid rgb(0 0 0 / 10%);
  border-top-color: rgb(255 255 255 / 45%);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 40%), 0 2px 6px rgb(0 0 0 / 18%);
}
/* Window buttons (minimize, maximize, close) together in a small glass capsule: plain
   icons, a soft circle when pointed at, red for close. */
windowcontrols {
  background-color: var(--man-glass-fill);
  border: 1px solid var(--man-glass-edge);
  border-top-color: var(--man-glass-rim);
  border-radius: 999px;
  padding: 2px 3px;
  border-spacing: 2px;
}
windowcontrols > button, windowcontrols > button > image {
  background-color: transparent;
  background-image: none;
  box-shadow: none;
  border: 0;
}
windowcontrols > button {
  min-width: 26px;
  min-height: 26px;
  padding: 0;
  margin: 0;
}
windowcontrols > button > image {
  padding: 5px;
  border-radius: 999px;
}
windowcontrols > button:hover > image {
  background-color: var(--man-glass-hover);
}
windowcontrols > button:active > image {
  background-color: var(--man-glass-active);
}
windowcontrols > button.close:hover > image {
  background-color: rgb(229 72 77);
  color: white;
}
/* The selected place in a sidebar: a blue pill with white text and icon. */
.navigation-sidebar > row:selected, .navigation-sidebar > row:selected:hover,
placessidebar row:selected {
  background-color: var(--accent-bg-color);
  color: var(--accent-fg-color);
  border-radius: 10px;
}
.navigation-sidebar > row:selected image, placessidebar row:selected image {
  color: var(--accent-fg-color);
}
/* Switches: a glass knob. */
switch > slider {
  background-image: linear-gradient(to bottom, rgb(255 255 255 / 100%), rgb(240 240 244 / 100%));
  border: 1px solid rgb(255 255 255 / 90%);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 100%), 0 1px 4px rgb(0 0 0 / 28%);
}
/* Text fields: a glass rim. */
entry, spinbutton {
  border: 1px solid var(--man-glass-edge);
  box-shadow: inset 0 1px 1px var(--man-glass-drop);
}
`;

// See-through windows (an option, off unless chosen in Settings): the app's own
// colours get transparency and MAN Blur blurs behind the window.
const SEE_THROUGH_MARK = '/* MAN Glass: see-through windows */';
const SEE_THROUGH_CSS = `${SEE_THROUGH_MARK}
/* The window is a pane of light glass (blurred behind); the sidebar and the content
   float on it as solid, rounded panels with a small gap all round. */
:root {
  --window-bg-color: rgb(236 242 250 / 52%);
  --headerbar-bg-color: transparent;
  --headerbar-backdrop-color: transparent;
  --headerbar-shade-color: transparent;
  --sidebar-bg-color: rgb(255 255 255 / 96%);
  --sidebar-backdrop-color: rgb(252 252 254 / 96%);
  --secondary-sidebar-bg-color: rgb(255 255 255 / 96%);
  --view-bg-color: rgb(255 255 255 / 97%);
  --man-panel-shadow: rgb(0 0 0 / 8%);
}
@media (prefers-color-scheme: dark) {
  :root {
    --window-bg-color: rgb(20 24 34 / 55%);
    --sidebar-bg-color: rgb(36 38 46 / 96%);
    --sidebar-backdrop-color: rgb(34 36 42 / 96%);
    --secondary-sidebar-bg-color: rgb(36 38 46 / 96%);
    --view-bg-color: rgb(30 32 40 / 97%);
    --man-panel-shadow: rgb(0 0 0 / 30%);
  }
}
.sidebar-pane {
  margin: 8px 0 8px 8px;
  border-radius: 18px;
  background-color: var(--sidebar-bg-color);
  box-shadow: 0 1px 4px var(--man-panel-shadow);
}
.content-pane {
  margin: 8px;
  border-radius: 18px;
  background-color: var(--view-bg-color);
  box-shadow: 0 1px 4px var(--man-panel-shadow);
}
.sidebar-pane headerbar, .content-pane headerbar,
.sidebar-pane .top-bar, .content-pane .top-bar {
  background-color: transparent;
  box-shadow: none;
}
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
        this._setWindows(on, see);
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
        // The Shell's own choice (MAN Bar keeps the Shell dark even in light style).
        const light = Main.getStyleVariant() === 'light';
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
            this._configureSurfaces();
            this._configureApplicationBlur();
            if (!enabled)
                manager.enableExtension(BLUR_UUID);
        } else if (enabled) {
            manager.disableExtension(BLUR_UUID);
        }
    }

    /// The desktop's surfaces in liquid glass (MAN Blur's pipeline_man_glass: frost,
    /// edge refraction, shine) with MAN's own tint from stylesheet.css instead of
    /// MAN Blur's dark one.
    _configureSurfaces() {
        const want = {
            'com.man.desktop.blur.popup': {'pipeline': ['s', 'pipeline_man_glass'], 'pipeline-auto-mode': ['b', false], 'style-popup': ['i', 0]},
            'com.man.desktop.blur.panel': {'pipeline': ['s', 'pipeline_man_glass'], 'pipeline-auto-mode': ['b', false], 'override-background': ['b', false], 'static-blur': ['b', false]},
            'com.man.desktop.blur.man-dock': {'pipeline': ['s', 'pipeline_man_glass'], 'pipeline-auto-mode': ['b', false]},
            'com.man.desktop.blur.appfolder': {'pipeline': ['s', 'pipeline_man_glass'], 'pipeline-auto-mode': ['b', false]},
            'com.man.desktop.blur.applications': {'pipeline': ['s', 'pipeline_man_windows'], 'pipeline-auto-mode': ['b', false]},
        };
        for (const [schema, keys] of Object.entries(want)) {
            let settings;
            try {
                settings = new Gio.Settings({schema_id: schema});
            } catch {
                continue;
            }
            for (const [key, [type, value]] of Object.entries(keys)) {
                if (!settings.settings_schema.has_key(key))
                    continue;
                const v = new GLib.Variant(type, value);
                if (!settings.get_value(key).equal(v))
                    settings.set_value(key, v);
            }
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
        set('blur-menus', new GLib.Variant('b', false));
    }

    // ── app windows ──

    _cssPath() {
        return GLib.build_filenamev([GLib.get_user_config_dir(), 'gtk-4.0', 'gtk.css']);
    }

    _cssPresent() {
        try {
            const [ok, bytes] = GLib.file_get_contents(this._cssPath());
            return ok && new TextDecoder().decode(bytes).includes(SEE_THROUGH_MARK);
        } catch {
            return false;
        }
    }

    _setWindows(glass, see) {
        this._cssOn = glass && see;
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
        const block = glass ? `${CSS_BEGIN}${CONTROLS_CSS}${see ? SEE_THROUGH_CSS : ''}${CSS_END}\n` : '';
        const wanted = block + rest;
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
