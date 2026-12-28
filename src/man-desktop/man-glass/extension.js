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
import St from 'gi://St';

import * as BoxPointer from 'resource:///org/gnome/shell/ui/boxpointer.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {Extension, InjectionManager} from 'resource:///org/gnome/shell/extensions/extension.js';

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
headerbar button.image-button:not(.suggested-action):not(.destructive-action):not(.minimize):not(.maximize):not(.close) {
  min-width: 32px;
  min-height: 32px;
  border-radius: 999px;
}
headerbar menubutton > button, headerbar splitbutton > button, headerbar button.text-button {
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
/* Messages at the bottom of a window and buttons over pictures are dark in both looks: white
   glass would hide their white words. */
toast, .osd {
  --man-glass-fill: rgb(255 255 255 / 14%);
  --man-glass-hover: rgb(255 255 255 / 22%);
  --man-glass-active: rgb(255 255 255 / 10%);
  --man-glass-shine-top: rgb(255 255 255 / 17%);
  --man-glass-shine-bottom: rgb(255 255 255 / 2%);
  --man-glass-edge: rgb(255 255 255 / 9%);
  --man-glass-rim: rgb(255 255 255 / 30%);
  --man-glass-inner: rgb(255 255 255 / 20%);
  --man-glass-drop: rgb(0 0 0 / 35%);
}
/* Buttons with text or an icon (also the flat ones in title bars and toolbars: macOS 26
   puts them in glass capsules). Not the window controls, not colour or picture buttons. */
button.text-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link):not(.minimize):not(.maximize):not(.close),
button.image-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link):not(.minimize):not(.maximize):not(.close),
button.image-text-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link):not(.minimize):not(.maximize):not(.close),
headerbar button.text-button:not(.suggested-action):not(.destructive-action):not(.minimize):not(.maximize):not(.close),
headerbar button.image-button:not(.suggested-action):not(.destructive-action):not(.minimize):not(.maximize):not(.close),
headerbar button.image-text-button:not(.suggested-action):not(.destructive-action):not(.minimize):not(.maximize):not(.close),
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
button.text-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link):not(.minimize):not(.maximize):not(.close):hover,
button.image-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link):not(.minimize):not(.maximize):not(.close):hover,
button.image-text-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link):not(.minimize):not(.maximize):not(.close):hover,
headerbar button.text-button:not(.suggested-action):not(.destructive-action):not(.minimize):not(.maximize):not(.close):hover,
headerbar button.image-button:not(.suggested-action):not(.destructive-action):not(.minimize):not(.maximize):not(.close):hover,
headerbar button.image-text-button:not(.suggested-action):not(.destructive-action):not(.minimize):not(.maximize):not(.close):hover,
.toolbar button.text-button:not(.suggested-action):not(.destructive-action):hover,
.toolbar button.image-button:not(.suggested-action):not(.destructive-action):hover,
.toolbar button.image-text-button:not(.suggested-action):not(.destructive-action):hover,
splitbutton > button:hover,
menubutton:not(.flat) > button:hover,
dropdown > button:hover {
  background-color: var(--man-glass-hover);
}
button.text-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link):not(.minimize):not(.maximize):not(.close):active,
button.image-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link):not(.minimize):not(.maximize):not(.close):active,
button.image-text-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link):not(.minimize):not(.maximize):not(.close):active,
headerbar button.text-button:not(.suggested-action):not(.destructive-action):not(.minimize):not(.maximize):not(.close):active,
headerbar button.image-button:not(.suggested-action):not(.destructive-action):not(.minimize):not(.maximize):not(.close):active,
headerbar button.image-text-button:not(.suggested-action):not(.destructive-action):not(.minimize):not(.maximize):not(.close):active {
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
windowcontrols.end:not(.empty), windowcontrols.start:not(.empty) {
  background-color: var(--man-glass-fill);
  background-image: none;
  border: 1px solid var(--man-glass-edge);
  border-radius: 999px;
  box-shadow: 0 1px 3px var(--man-glass-drop);
  padding: 2px 4px;
  margin: 0 2px;
  border-spacing: 0;
}
headerbar windowcontrols > button.image-button,
windowcontrols > button.minimize, windowcontrols > button.maximize, windowcontrols > button.close {
  background-color: transparent;
  background-image: none;
  box-shadow: none;
  border: none;
  outline: none;
  min-width: 30px;
  min-height: 30px;
  padding: 0;
  margin: 0;
}
windowcontrols > button > image {
  background-color: transparent;
  background-image: none;
  box-shadow: none;
  border: none;
  padding: 6px;
  margin: 0;
  border-radius: 999px;
  -gtk-icon-size: 14px;
}
windowcontrols > button:hover > image {
  background-color: rgb(0 0 0 / 7%);
}
windowcontrols > button:active > image {
  background-color: rgb(0 0 0 / 13%);
}
windowcontrols > button.close:hover > image {
  background-color: rgb(229 72 77);
  color: white;
}
@media (prefers-color-scheme: dark) {
  windowcontrols > button:hover > image { background-color: rgb(255 255 255 / 12%); }
  windowcontrols > button:active > image { background-color: rgb(255 255 255 / 18%); }
}
headerbar button:disabled {
  background-color: transparent;
  background-image: none;
  box-shadow: none;
  border-color: transparent;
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
/* Number fields inside setting rows stay plain, as GNOME draws them. */
row.spin spinbutton, row spinbutton.flat {
  border-color: transparent;
  box-shadow: none;
  background-color: transparent;
}
`;

// MAN's window style, always (glass on or off): a frame around the window with solid,
// rounded panels floating on it: one for a simple app, or a sidebar panel and a
// content panel. Window corners 20 px, panels 12 px with an 8 px gap, so the corners
// run parallel. Without glass the frame is solid MAN navy; with glass it turns to clear
// navy glass (SEE_THROUGH_CSS below) and MAN Blur blurs behind it.
// GTK 3: the title bar in MAN's frame colour (white text, soft round buttons), round
// top corners. Only title bars of CSD windows (GTK's own and libhandy's): menus and
// apps drawing their own title bar keep their look.
const GTK3_BARS = ['window.csd headerbar', 'window.unified headerbar', 'window.csd > .titlebar:not(headerbar)'];
const gtk3 = (suffix, rules) => `${GTK3_BARS.map(b => b + suffix).join(',\n')} {\n${rules}\n}\n`;
const GTK3_CSS = `
window.csd > decoration, window.csd { border-radius: 14px 14px 0 0; }
window.csd > headerbar.titlebar, window.csd > .titlebar:not(headerbar) { border-radius: 14px 14px 0 0; }
${gtk3('', `  background: rgb(26, 34, 54);
  border-color: rgb(26, 34, 54);
  box-shadow: inset 0 1px rgba(255, 255, 255, 0.14);
  color: white;`)}
${gtk3(':backdrop', '  background: rgb(36, 44, 66);\n  color: rgba(255, 255, 255, 0.7);')}
${gtk3(' label', '  color: inherit;')}
${gtk3(' button', `  background: rgba(255, 255, 255, 0.08);
  border-color: transparent;
  box-shadow: none;
  color: white;
  -gtk-icon-shadow: none;
  text-shadow: none;`)}
${gtk3(' button:hover', '  background: rgba(255, 255, 255, 0.18);')}
${gtk3(' button:active', '  background: rgba(255, 255, 255, 0.28);')}
${gtk3(' button:checked', '  background: rgba(255, 255, 255, 0.28);')}
${gtk3(' entry', `  background: rgba(255, 255, 255, 0.10);
  border-color: rgba(255, 255, 255, 0.12);
  color: white;
  box-shadow: none;`)}`;

const WINDOWS_CSS = `
:root {
  --window-radius: 20px;
  --man-panel-bg: rgb(255 255 255);
  --man-panel-edge: rgb(0 0 0 / 6%);
  --man-panel-shadow: rgb(0 0 0 / 10%);
  --man-frame: rgb(26 34 54);
  --man-frame-rim: rgb(255 255 255 / 16%);
  --headerbar-bg-color: transparent;
  --headerbar-backdrop-color: transparent;
  --headerbar-shade-color: transparent;
  --headerbar-darker-shade-color: transparent;
  --sidebar-bg-color: rgb(255 255 255);
  --sidebar-backdrop-color: rgb(255 255 255);
  --sidebar-shade-color: transparent;
  --secondary-sidebar-bg-color: rgb(255 255 255);
  --secondary-sidebar-backdrop-color: rgb(255 255 255);
  --view-bg-color: rgb(255 255 255);
}
@media (prefers-color-scheme: dark) {
  :root {
    --man-panel-bg: rgb(30 32 38);
    --man-panel-edge: rgb(255 255 255 / 7%);
    --man-panel-shadow: rgb(0 0 0 / 35%);
    --man-frame: rgb(18 24 40);
    --sidebar-bg-color: rgb(30 32 38);
    --sidebar-backdrop-color: rgb(30 32 38);
    --secondary-sidebar-bg-color: rgb(30 32 38);
    --secondary-sidebar-backdrop-color: rgb(30 32 38);
    --view-bg-color: rgb(30 32 38);
  }
}
/* The frame: the window itself is clear and the layer just inside it carries the
   colour, so the frame has round corners (the window's own background stays square). */
window.background:not(.dialog):not(.messagedialog) {
  background-color: transparent;
}
window.background:not(.dialog):not(.messagedialog) > * {
  background-color: var(--man-frame);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 30%), inset 0 0 0 1px var(--man-frame-rim);
}
window.csd.background:not(.dialog):not(.messagedialog):not(.maximized):not(.tiled):not(.tiled-top):not(.tiled-bottom):not(.tiled-left):not(.tiled-right):not(.fullscreen) > * {
  border-radius: 20px;
}
/* The panels. */
window.background:not(.dialog):not(.messagedialog) toolbarview,
window.background:not(.dialog):not(.messagedialog) .sidebar-pane,
window.background:not(.dialog):not(.messagedialog) .content-pane {
  margin: 8px;
  border-radius: 12px;
  background-color: var(--man-panel-bg);
  box-shadow: 0 0 0 1px var(--man-panel-edge), 0 2px 6px var(--man-panel-shadow);
}
window.background:not(.dialog):not(.messagedialog) .sidebar-pane {
  margin-right: 0;
}
/* Nothing inside a panel becomes a panel again. */
window.background:not(.dialog):not(.messagedialog) toolbarview toolbarview,
window.background:not(.dialog):not(.messagedialog) .sidebar-pane toolbarview,
window.background:not(.dialog):not(.messagedialog) .content-pane toolbarview,
window.background:not(.dialog):not(.messagedialog) .content-pane .sidebar-pane,
window.background:not(.dialog):not(.messagedialog) .content-pane .content-pane,
dialog toolbarview, sheet toolbarview, popover toolbarview {
  margin: 0;
  border-radius: 0;
  background-color: transparent;
  box-shadow: none;
}
headerbar, .top-bar, .bottom-bar, actionbar, searchbar > revealer > box {
  background-color: transparent;
  box-shadow: none;
}
`;

// The glass layer for windows (glass on, and "see-through windows" in Settings): the
// frame becomes clear navy glass and MAN Blur blurs behind it. Its first line marks a
// gtk.css with see-through windows (apps that read it stay see-through until closed).
const SEE_THROUGH_MARK = '/* MAN Glass: see-through windows */';
const SEE_THROUGH_CSS = `${SEE_THROUGH_MARK}
:root {
  --man-frame: rgb(14 22 40 / 46%);
  --man-frame-rim: rgb(255 255 255 / 12%);
}
window.background:not(.dialog):not(.messagedialog) > * {
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 42%), inset 0 0 0 1px var(--man-frame-rim);
}
`;

// The glass layer for controls (glass on): Liquid Glass like rust-glass draws it. A
// coloured fringe at the rim (light splits a little at a glass edge: red bends more
// than blue), a brighter top rim, a shine that follows the pointer's hover, and a
// springy press: the capsule squeezes and bounces back. Off: the same capsules, solid.
const BUTTONS = [
  'button.text-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link):not(.minimize):not(.maximize):not(.close)',
  'button.image-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link):not(.minimize):not(.maximize):not(.close)',
  'button.image-text-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd):not(.link):not(.minimize):not(.maximize):not(.close)',
  'headerbar button.text-button:not(.suggested-action):not(.destructive-action):not(.minimize):not(.maximize):not(.close)',
  'headerbar button.image-button:not(.suggested-action):not(.destructive-action):not(.minimize):not(.maximize):not(.close)',
  'headerbar button.image-text-button:not(.suggested-action):not(.destructive-action):not(.minimize):not(.maximize):not(.close)',
  'splitbutton > button',
  'menubutton:not(.flat) > button',
  'dropdown > button',
  'button.suggested-action',
  'button.destructive-action',
];
const LIQUID_CSS = `
${BUTTONS.join(',\n')} {
  transition: transform 420ms cubic-bezier(0.34, 1.56, 0.64, 1), background-color 200ms ease-out, box-shadow 260ms ease-out;
  box-shadow: inset 0 1px 0 var(--man-glass-inner), inset 1px 0 0 rgb(255 90 110 / 14%), inset -1px 0 0 rgb(90 150 255 / 16%), inset 0 -1px 0 rgb(120 180 255 / 10%), 0 1px 3px var(--man-glass-drop);
}
${BUTTONS.map(b => `${b}:hover`).join(',\n')} {
  box-shadow: inset 0 1px 0 var(--man-glass-rim), inset 1px 0 0 rgb(255 90 110 / 22%), inset -1px 0 0 rgb(90 150 255 / 26%), inset 0 -1px 0 rgb(120 180 255 / 16%), 0 2px 8px var(--man-glass-drop);
}
${BUTTONS.map(b => `${b}:active`).join(',\n')} {
  transform: scale(0.94, 0.9);
  transition: transform 90ms ease-out, background-color 90ms ease-out;
}
switch {
  transition: background-color 260ms ease-out;
}
switch > slider {
  transition: transform 360ms cubic-bezier(0.34, 1.56, 0.64, 1);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 100%), inset 1px 0 0 rgb(255 90 110 / 18%), inset -1px 0 0 rgb(90 150 255 / 22%), 0 1px 4px rgb(0 0 0 / 28%);
}
switch:active > slider {
  transform: scale(1.18, 1);
}
scale > trough > slider {
  transition: transform 360ms cubic-bezier(0.34, 1.56, 0.64, 1);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 100%), inset 1px 0 0 rgb(255 90 110 / 18%), inset -1px 0 0 rgb(90 150 255 / 22%), 0 1px 4px rgb(0 0 0 / 28%);
}
scale:active > trough > slider {
  transform: scale(1.35, 1.1);
}
windowcontrols.end:not(.empty), windowcontrols.start:not(.empty) {
  box-shadow: inset 0 1px 0 var(--man-glass-inner), inset 1px 0 0 rgb(255 90 110 / 12%), inset -1px 0 0 rgb(90 150 255 / 14%), 0 1px 3px var(--man-glass-drop);
}
`;
const GLASS_CONTROLS_CSS = glass => glass ? LIQUID_CSS : '';

// The desktop's buttons that move like liquid glass when pressed.
const LIQUID_CLASSES = ['quick-toggle', 'icon-button', 'panel-button', 'man-bar-logo', 'man-bar-pill',
    'man-launcher-app', 'man-launcher-tab', 'popup-menu-item', 'modal-dialog-button', 'message', 'app-well-app',
    'overview-tile', 'show-apps', 'man-player-button'];

function liquidTarget(actor) {
    for (let a = actor, depth = 0; a && depth < 6; a = a.get_parent(), depth++) {
        if (!(a instanceof St.Widget))
            continue;
        if (LIQUID_CLASSES.some(c => a.has_style_class_name(c)))
            return a;
    }
    return null;
}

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
        for (const c of ['man-style', 'man-glass', 'man-glass-off', 'man-glass-light'])
            Main.uiGroup.remove_style_class_name(c);
        this._setAnimations(false);
        this._setLiquid(false);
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
        this._setGtk3();
        // Off, but see-through windows still open: their blur stays until they close.
        this._lingering = !on && this._glassWindows.size > 0;
        this._setBlur(on || this._lingering);
        this._setDesktop(on);
        const animated = on && this._settings.get_boolean('animations') &&
            this._interface.get_boolean('enable-animations');
        this._setAnimations(animated);
        this._setLiquid(animated);
    }

    // ── Liquid motion (like rust-glass's springs) ──
    //
    // With glass and animations on: a pressed button of the desktop (bar, Quick
    // Settings, menus, the launcher) squeezes a little and springs back past its size,
    // and menus spring open from the side they come from, as drops of glass.

    _setLiquid(on) {
        if (on === Boolean(this._liquidInjections))
            return;
        if (!on) {
            this._releaseLiquid(false);
            this._liquidInjections.clear();
            this._liquidInjections = null;
            global.stage.disconnectObject(this._liquidStage ?? this);
            this._liquidStage = null;
            return;
        }
        this._liquidInjections = new InjectionManager();
        this._liquidInjections.overrideMethod(BoxPointer.BoxPointer.prototype, 'open', original => function (animate, onComplete) {
            original.call(this, animate, onComplete);
            if (!animate)
                return;
            const side = this._arrowSide;
            const px = side === St.Side.LEFT ? 0 : side === St.Side.RIGHT ? 1 : 0.5;
            const py = side === St.Side.TOP ? 0 : side === St.Side.BOTTOM ? 1 : 0.5;
            this.set_pivot_point(px, py);
            this.set_scale(0.92, 0.84);
            this.ease({scale_x: 1, scale_y: 1, duration: 420, mode: Clutter.AnimationMode.EASE_OUT_BACK});
        });
        this._liquidStage = {};
        global.stage.connectObject('captured-event', (_stage, event) => {
            const type = event.type();
            if (type !== Clutter.EventType.BUTTON_PRESS && type !== Clutter.EventType.TOUCH_BEGIN &&
                type !== Clutter.EventType.BUTTON_RELEASE && type !== Clutter.EventType.TOUCH_END)
                return Clutter.EVENT_PROPAGATE;
            const press = type === Clutter.EventType.BUTTON_PRESS || type === Clutter.EventType.TOUCH_BEGIN;
            if (press) {
                const target = liquidTarget(global.stage.get_event_actor(event));
                if (!target)
                    return Clutter.EVENT_PROPAGATE;
                this._releaseLiquid(false);
                this._pressed = target;
                // A button can go away while pressed (a menu item closing its menu).
                this._pressedDestroy = target.connect('destroy', () => {
                    this._pressed = null;
                    this._pressedDestroy = 0;
                });
                target.set_pivot_point(0.5, 0.5);
                target.ease({scale_x: 0.93, scale_y: 0.9, duration: 90, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
            } else {
                this._releaseLiquid(true);
            }
            return Clutter.EVENT_PROPAGATE;
        }, this._liquidStage);
    }

    /// Lets the pressed button go: springing back, or at once.
    _releaseLiquid(spring) {
        const target = this._pressed;
        if (!target)
            return;
        target.disconnect(this._pressedDestroy);
        this._pressed = null;
        this._pressedDestroy = 0;
        if (spring) {
            target.ease({scale_x: 1, scale_y: 1, duration: 520, mode: Clutter.AnimationMode.EASE_OUT_ELASTIC});
        } else {
            target.remove_all_transitions();
            target.set_scale(1, 1);
        }
    }

    // ── the desktop ──

    _setDesktop(on) {
        // MAN's style for the desktop's surfaces stays with glass off (solid navy).
        Main.uiGroup.add_style_class_name('man-style');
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
            'com.man.desktop.blur.applications': {'pipeline': ['s', 'pipeline_man_glass'], 'pipeline-auto-mode': ['b', false], 'corner-radius': ['i', 20]},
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
        // MAN's style is always there; the glass layer only with glass on.
        const block = `${CSS_BEGIN}${CONTROLS_CSS}${WINDOWS_CSS}${see ? SEE_THROUGH_CSS : ''}${GLASS_CONTROLS_CSS(glass)}${CSS_END}\n`;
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

    /// GTK 3 apps (Connections, Disks, Verse…): MAN's navy frame on top, rounded like
    /// the GTK 4 windows. GTK 3 has no colour variables or dark media query, so this is
    /// a fixed layer, the same with glass on and off.
    _setGtk3() {
        const dir = GLib.build_filenamev([GLib.get_user_config_dir(), 'gtk-3.0']);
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
        const wanted = `${CSS_BEGIN}${GTK3_CSS}${CSS_END}\n${rest}`;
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
