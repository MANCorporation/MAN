// MAN Launcher: the apps in a floating glass window (like the macOS apps window):
// a search field, category tabs, the apps used most, then every app by category.
// Opened by the MAN button in the bar; Escape or a click outside closes it.

import Clutter from 'gi://Clutter';
import Cogl from 'gi://Cogl';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Pango from 'gi://Pango';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const ICON_SIZE = 64;
const TILE_WIDTH = 118;

// Marks a string for translation without translating it yet.
const Nt = s => s;

function t(s) {
    const m = GLib.dgettext('man-settings', s);
    return m !== s ? m : GLib.dgettext('gnome-shell', s);
}

// Freedesktop categories → the launcher's groups (first match wins).
const GROUPS = [
    {id: 'social', name: Nt('Social'),
        cats: ['Network', 'Email', 'Chat', 'InstantMessaging', 'WebBrowser', 'Telephony', 'IRCClient', 'VideoConference', 'News']},
    {id: 'creativity', name: Nt('Creativity'),
        cats: ['Graphics', 'AudioVideo', 'Audio', 'Video', 'Photography', 'Music', '2DGraphics', '3DGraphics', 'RasterGraphics', 'VectorGraphics', 'Player', 'Recorder']},
    {id: 'productivity', name: Nt('Productivity & Finance'),
        cats: ['Office', 'Finance', 'Calendar', 'ContactManagement', 'WordProcessor', 'Spreadsheet', 'Presentation', 'Education', 'Science', 'Dictionary', 'ProjectManagement', 'Development']},
    {id: 'games', name: Nt('Games'), cats: ['Game']},
    {id: 'utilities', name: Nt('Utilities'),
        cats: ['Utility', 'System', 'Settings', 'Accessories', 'FileManager', 'FileTools', 'Monitor', 'TerminalEmulator', 'Security', 'Archiving', 'Calculator', 'Clock', 'TextEditor', 'PackageManager']},
];
const OTHER = {id: 'other', name: Nt('Other')};

function groupOf(info) {
    const cats = (info.get_categories() ?? '').split(';').filter(c => c);
    for (const g of GROUPS) {
        if (cats.some(c => g.cats.includes(c)))
            return g.id;
    }
    return OTHER.id;
}

// Cuts an actor to a rounded rectangle (soft 1 px edge): the launcher's glass.
const MASK_DECLARATIONS = `
uniform float width;
uniform float height;
uniform float radius;
`;
const MASK_CODE = `
vec2 man_size = vec2(width, height);
vec2 man_half = man_size * 0.5;
vec2 man_q = abs(cogl_tex_coord_in[0].st * man_size - man_half) - man_half + vec2(radius);
float man_d = length(max(man_q, vec2(0.0))) + min(max(man_q.x, man_q.y), 0.0) - radius;
cogl_color_out *= clamp(0.5 - man_d, 0.0, 1.0);
`;

const RoundedMask = GObject.registerClass(
class RoundedMask extends Clutter.ShaderEffect {
    _init(radius) {
        super._init();
        this._radius = radius;
    }

    vfunc_get_static_snippet() {
        return Cogl.Snippet.new(Cogl.SnippetHook.FRAGMENT, MASK_DECLARATIONS, MASK_CODE);
    }

    vfunc_paint_target(node, context) {
        const actor = this.get_actor();
        this.set_uniform_float('width', 1, [actor.width]);
        this.set_uniform_float('height', 1, [actor.height]);
        this.set_uniform_float('radius', 1, [this._radius]);
        super.vfunc_paint_target(node, context);
    }
});

const AppTile = GObject.registerClass(
class AppTile extends St.Button {
    _init(app, onLaunch) {
        const box = new St.BoxLayout({orientation: Clutter.Orientation.VERTICAL, x_align: Clutter.ActorAlign.CENTER});
        box.add_child(app.create_icon_texture(ICON_SIZE));
        const label = new St.Label({text: app.get_name(), style_class: 'man-launcher-app-name',
            x_align: Clutter.ActorAlign.CENTER});
        label.clutter_text.ellipsize = Pango.EllipsizeMode.END;
        box.add_child(label);
        super._init({style_class: 'man-launcher-app', child: box, can_focus: true,
            reactive: true, track_hover: true, accessible_name: app.get_name()});
        this.app = app;
        this.connect('clicked', () => onLaunch(app));
    }
});

export class Launcher {
    constructor() {
        this._backdrop = new St.Widget({style_class: 'man-launcher-backdrop', reactive: true,
            visible: false, opacity: 0});
        this._backdrop.connect('button-release-event', (actor, event) => {
            if (global.stage.get_event_actor(event) !== this._backdrop)
                return Clutter.EVENT_PROPAGATE;
            this.close();
            return Clutter.EVENT_STOP;
        });
        this._backdrop.connect('key-press-event', (actor, event) => this._onKey(event));

        // MAN glass: the same MAN Blur glass pipeline as the bar and the menus (see
        // _attachGlass), under the launcher's own navy tint.
        this._frame = new St.Widget({layout_manager: new Clutter.BinLayout(), reactive: true});
        this._frame.set_pivot_point(0.5, 0.5);
        this._backdrop.add_child(this._frame);
        this._panel = new St.BoxLayout({style_class: 'man-launcher', orientation: Clutter.Orientation.VERTICAL,
            reactive: true, x_expand: true, y_expand: true});
        this._frame.add_child(this._panel);

        // Header: an icon and the search field.
        const header = new St.BoxLayout({style_class: 'man-launcher-header'});
        header.add_child(new St.Icon({icon_name: 'view-app-grid-symbolic', style_class: 'man-launcher-header-icon',
            y_align: Clutter.ActorAlign.CENTER}));
        this._entry = new St.Entry({style_class: 'man-launcher-search', hint_text: t('Applications'),
            can_focus: true, x_expand: true, y_align: Clutter.ActorAlign.CENTER});
        this._entry.clutter_text.connect('text-changed', () => this._rebuild());
        this._entry.clutter_text.connect('activate', () => {
            if (this._first)
                this._launch(this._first);
        });
        header.add_child(this._entry);
        this._panel.add_child(header);

        // Category tabs: click one to show only its apps, click it again for all apps.
        this._tabs = new St.BoxLayout({style_class: 'man-launcher-tabs'});
        this._tabButtons = new Map();
        for (const g of [...GROUPS, OTHER]) {
            const b = new St.Button({style_class: 'man-launcher-tab', label: t(g.name), x_expand: true,
                can_focus: true});
            b.connect('clicked', () => {
                this._group = this._group === g.id ? null : g.id;
                for (const [id, btn] of this._tabButtons)
                    btn.checked = id === this._group;
                this._rebuild();
            });
            this._tabButtons.set(g.id, b);
            this._tabs.add_child(b);
        }
        this._panel.add_child(this._tabs);

        this._content = new St.BoxLayout({orientation: Clutter.Orientation.VERTICAL, style_class: 'man-launcher-content'});
        this._scroll = new St.ScrollView({style_class: 'man-launcher-scroll', x_expand: true, y_expand: true,
            hscrollbar_policy: St.PolicyType.NEVER, vscrollbar_policy: St.PolicyType.AUTOMATIC,
            child: this._content});
        this._panel.add_child(this._scroll);

        Main.layoutManager.addTopChrome(this._backdrop);
        this._group = null;
    }

    // MAN glass behind the launcher: a live copy of the desktop and windows behind it, cut
    // to the launcher's rounded shape, through MAN Blur's own glass pipeline (the one the
    // bar uses). Without MAN Blur, a plain blur.
    async _attachGlass() {
        if (this._glass || this._glassLoading)
            return;
        this._glassLoading = true;
        const scale = St.ThemeContext.get_for_stage(global.stage).scale_factor;
        const glass = new Clutter.Actor({x_expand: true, y_expand: true, clip_to_allocation: true});
        glass.add_effect(new RoundedMask(30 * scale));
        this._clone = new Clutter.Clone({source: global.window_group});
        glass.add_child(this._clone);
        const blur = global.man_blur ?? global.blur_my_shell;
        try {
            if (!blur?._effects_manager || !blur?._pipelines_manager)
                throw new Error('MAN Blur is off');
            const dir = blur.path ?? '/usr/share/gnome-shell/extensions/man-blur@man.invalid';
            const {Pipeline} = await import(`file://${dir}/pipelines/pipeline.js`);
            this._glassPipeline = new Pipeline(blur._effects_manager, blur._pipelines_manager,
                'pipeline_man_glass', glass);
            for (const effect of this._glassPipeline.effects ?? []) {
                if ('corner_radius' in effect)
                    effect.corner_radius = 30 * scale;
            }
        } catch (e) {
            console.warn(`MAN Launcher: plain blur (${e.message})`);
            glass.add_effect(new Shell.BlurEffect({radius: 40, brightness: 0.9, mode: Shell.BlurMode.ACTOR}));
        }
        this._glassLoading = false;
        if (!this._frame) {
            glass.destroy();
            return;
        }
        this._glass = glass;
        this._frame.insert_child_below(glass, this._panel);
        this._placeClone();
    }

    _placeClone() {
        if (!this._clone)
            return;
        const monitor = Main.layoutManager.primaryMonitor;
        this._clone.set_position(-(monitor.x + this._frame.x), -(monitor.y + this._frame.y));
    }

    get isOpen() {
        return this._open === true;
    }

    toggle() {
        if (this._open)
            this.close();
        else
            this.open();
    }

    open() {
        if (this._open)
            return;
        if (Main.overview.visible)
            Main.overview.hide();
        this._open = true;
        const monitor = Main.layoutManager.primaryMonitor;
        const work = Main.layoutManager.getWorkAreaForMonitor(Main.layoutManager.primaryIndex);
        this._backdrop.set_position(monitor.x, monitor.y);
        this._backdrop.set_size(monitor.width, monitor.height);
        const scale = St.ThemeContext.get_for_stage(global.stage).scale_factor;
        this._cols = Math.max(4, Math.min(7, Math.floor((monitor.width * 0.62) / (TILE_WIDTH * scale))));
        const width = Math.round((this._cols * TILE_WIDTH + 44 + 26) * scale);
        const height = Math.round(Math.min(work.height - 40 * scale, Math.max(420 * scale, monitor.height * 0.66)));
        this._frame.set_size(width, height);
        this._frame.set_position(Math.round((monitor.width - width) / 2),
            Math.round(work.y - monitor.y + (work.height - height) / 2));

        this._entry.text = '';
        this._group = null;
        for (const b of this._tabButtons.values())
            b.checked = false;
        this._rebuild();

        this._backdrop.show();
        this._attachGlass();
        this._placeClone();
        this._grab = Main.pushModal(this._backdrop);
        global.stage.set_key_focus(this._entry);
        this._frame.set_scale(0.94, 0.94);
        this._backdrop.ease({opacity: 255, duration: 180, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
        this._frame.ease({scale_x: 1, scale_y: 1, duration: 260, mode: Clutter.AnimationMode.EASE_OUT_EXPO});
        this.onToggled?.(true);
    }

    close() {
        if (!this._open)
            return;
        this._open = false;
        if (this._grab) {
            Main.popModal(this._grab);
            this._grab = null;
        }
        this._frame.ease({scale_x: 0.96, scale_y: 0.96, duration: 160, mode: Clutter.AnimationMode.EASE_IN_QUAD});
        this._backdrop.ease({opacity: 0, duration: 160, mode: Clutter.AnimationMode.EASE_IN_QUAD,
            onComplete: () => this._backdrop.hide()});
        this.onToggled?.(false);
    }

    _onKey(event) {
        if (event.get_key_symbol() === Clutter.KEY_Escape) {
            if (this._entry.text)
                this._entry.text = '';
            else
                this.close();
            return Clutter.EVENT_STOP;
        }
        // Typing anywhere goes to the search field.
        if (global.stage.get_key_focus() !== this._entry.clutter_text && event.get_key_unicode() > ' ') {
            global.stage.set_key_focus(this._entry);
            this._entry.clutter_text.event(event, false);
            return Clutter.EVENT_STOP;
        }
        return Clutter.EVENT_PROPAGATE;
    }

    _launch(app) {
        this.close();
        app.activate();
    }

    _apps() {
        const system = Shell.AppSystem.get_default();
        const apps = [];
        const seen = new Set();
        for (const info of Shell.AppSystem.get_default().get_installed()) {
            if (!info.should_show())
                continue;
            const app = system.lookup_app(info.get_id());
            if (!app || seen.has(app.get_id()))
                continue;
            seen.add(app.get_id());
            apps.push({app, info, group: groupOf(info), name: app.get_name()});
        }
        apps.sort((a, b) => GLib.utf8_collate(a.name, b.name));
        return apps;
    }

    _rebuild() {
        this._content.destroy_all_children();
        this._first = null;
        const all = this._apps();
        const query = this._entry.text.trim().toLowerCase();

        if (query) {
            const found = all.filter(a => a.name.toLowerCase().includes(query) ||
                (a.info.get_keywords?.() ?? []).some(k => k.toLowerCase().includes(query)) ||
                (a.info.get_generic_name() ?? '').toLowerCase().includes(query));
            found.sort((a, b) => Number(!a.name.toLowerCase().startsWith(query)) -
                Number(!b.name.toLowerCase().startsWith(query)));
            this._addGrid(found.map(a => a.app));
            return;
        }
        if (this._group) {
            this._addGrid(all.filter(a => a.group === this._group).map(a => a.app));
            return;
        }
        // All apps: the ones used most first, then each group.
        const used = Shell.AppUsage.get_default().get_most_used()
            .filter(app => all.some(a => a.app === app)).slice(0, this._cols);
        if (used.length) {
            this._addGrid(used);
            this._content.add_child(new St.Widget({style_class: 'man-launcher-divider'}));
        }
        for (const g of [...GROUPS, OTHER]) {
            const apps = all.filter(a => a.group === g.id).map(a => a.app);
            if (!apps.length)
                continue;
            this._content.add_child(new St.Label({text: t(g.name), style_class: 'man-launcher-section'}));
            this._addGrid(apps);
        }
    }

    _addGrid(apps) {
        if (!apps.length) {
            this._content.add_child(new St.Label({text: t('No Results'), style_class: 'man-launcher-empty',
                x_align: Clutter.ActorAlign.CENTER}));
            return;
        }
        let row = null;
        apps.forEach((app, i) => {
            if (i % this._cols === 0) {
                row = new St.BoxLayout({style_class: 'man-launcher-row'});
                this._content.add_child(row);
            }
            row.add_child(new AppTile(app, a => this._launch(a)));
        });
        this._first ??= apps[0];
    }

    destroy() {
        this.close();
        this._backdrop.destroy();
        this._backdrop = null;
    }
}
