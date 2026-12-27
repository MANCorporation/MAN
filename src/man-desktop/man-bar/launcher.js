// MAN Launcher: the apps in a floating glass window (like the macOS apps window):
// a search field, category tabs, the apps used most, then every app by category.
// Opened by the MAN button in the bar; Escape or a click outside closes it.

import Clutter from 'gi://Clutter';
import Cogl from 'gi://Cogl';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Pango from 'gi://Pango';
import Shell from 'gi://Shell';
import Soup from 'gi://Soup?version=3.0';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as Util from 'resource:///org/gnome/shell/misc/util.js';

/** Lower case without accents, so that "kopir" finds "Kopírovat text". */
function plain(text) {
    return text.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '')
        .replace(/[łđøı]/g, c => ({'ł': 'l', 'đ': 'd', 'ø': 'o', 'ı': 'i'})[c]).normalize('NFC');
}

const ICON_SIZE = 64;
const TILE_WIDTH = 118;
const BROWSER_ID = 'org.gnome.Epiphany.desktop';
const SEARCH_URL = 'https://duckduckgo.com/?q=';
const SUGGEST_URL = 'https://duckduckgo.com/ac/?type=list&q=';
const USER_AGENT = 'MAN-Launcher/1.0 (https://mancorporation.com)';

// A small calculator for sums typed after a space: numbers, + - * / × ÷ ^ % and brackets.
// Returns null when the text is not a sum.
function calculate(text) {
    const s = text.replace(/×/g, '*').replace(/÷/g, '/').replace(/,/g, '.').replace(/\s+/g, '');
    if (!/^[0-9+\-*/^%().]+$/.test(s) || !/[0-9]/.test(s) || !/[+\-*/^%]/.test(s.replace(/^[-+]/, '')))
        return null;
    let i = 0;
    const expr = () => {
        let v = term();
        while (s[i] === '+' || s[i] === '-')
            v = s[i++] === '+' ? v + term() : v - term();
        return v;
    };
    const term = () => {
        let v = power();
        while (s[i] === '*' || s[i] === '/' || s[i] === '%') {
            const op = s[i++];
            const w = power();
            v = op === '*' ? v * w : op === '/' ? v / w : v % w;
        }
        return v;
    };
    const power = () => {
        const v = unary();
        if (s[i] === '^') {
            i++;
            return Math.pow(v, power());
        }
        return v;
    };
    const unary = () => {
        if (s[i] === '-') {
            i++;
            return -unary();
        }
        if (s[i] === '+') {
            i++;
            return unary();
        }
        return primary();
    };
    const primary = () => {
        if (s[i] === '(') {
            i++;
            const v = expr();
            if (s[i++] !== ')')
                throw new Error('bracket');
            return v;
        }
        const m = /^(\d+\.?\d*|\.\d+)/.exec(s.slice(i));
        if (!m)
            throw new Error('number');
        i += m[0].length;
        return parseFloat(m[0]);
    };
    try {
        const v = expr();
        if (i !== s.length || !Number.isFinite(v))
            return null;
        return {equation: s, value: Number(v.toPrecision(12)).toString()};
    } catch {
        return null;
    }
}

function stripTags(text) {
    return (text ?? '').replace(/<[^>]*>/g, '').replace(/&quot;/g, '"').replace(/&#039;/g, "'")
        .replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&').replace(/\s+/g, ' ').trim();
}

// Wikipedia in the language of the desktop (English when there is none).
function wikiLanguage() {
    const lang = (GLib.get_language_names()[0] ?? 'en').split(/[_.@]/)[0];
    return /^[a-z]{2,3}$/.test(lang) && lang !== 'C' ? lang : 'en';
}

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
        // The icon shows what the search does: apps and files, the web, or a sum.
        this._modeIcon = new St.Icon({icon_name: 'view-app-grid-symbolic', style_class: 'man-launcher-header-icon',
            y_align: Clutter.ActorAlign.CENTER});
        header.add_child(this._modeIcon);
        this._entry = new St.Entry({style_class: 'man-launcher-search', hint_text: t('Applications'),
            can_focus: true, x_expand: true, y_align: Clutter.ActorAlign.CENTER});
        // After the first space, before anything else is typed: a hint like the one above.
        this._ghost = new St.Label({text: t('Search the Web'), style_class: 'man-launcher-ghost',
            x_expand: true, x_align: Clutter.ActorAlign.FILL, y_align: Clutter.ActorAlign.CENTER,
            visible: false, reactive: false});
        this._entry.clutter_text.connect('text-changed', () => this._rebuild());
        this._entry.clutter_text.connect('activate', () => this._activate());
        const field = new St.Widget({layout_manager: new Clutter.BinLayout(), x_expand: true});
        field.add_child(this._entry);
        field.add_child(this._ghost);
        header.add_child(field);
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
        // Glass off: nothing blurred, a solid navy launcher (.man-launcher-solid).
        const on = Main.uiGroup.has_style_class_name('man-glass');
        if (on)
            this._panel.remove_style_class_name('man-launcher-solid');
        else
            this._panel.add_style_class_name('man-launcher-solid');
        if (!on) {
            this._detachGlass();
            return;
        }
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

    _detachGlass() {
        this._glassPipeline?.remove_pipeline_from_actor?.();
        this._glassPipeline?.remove_connections?.();
        this._glassPipeline = null;
        this._glass?.destroy();
        this._glass = null;
        this._clone = null;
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
        this._grab = Main.pushModal(this._backdrop, {actionMode: Shell.ActionMode.POPUP});
        global.stage.set_key_focus(this._entry);
        this._frame.set_scale(0.94, 0.94);
        this._backdrop.ease({opacity: 255, duration: 180, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
        this._frame.ease({scale_x: 1, scale_y: 1, duration: 260, mode: Clutter.AnimationMode.EASE_OUT_EXPO});
        this.onToggled?.(true);
    }

    // instant: at once, without the fade (when the overview opens in its place).
    close(instant = false) {
        if (!this._open)
            return;
        this._open = false;
        this._cancelWeb();
        this._cancelFiles();
        if (this._grab) {
            Main.popModal(this._grab);
            this._grab = null;
        }
        if (instant) {
            this._frame.remove_all_transitions();
            this._backdrop.remove_all_transitions();
            this._backdrop.opacity = 0;
            this._backdrop.hide();
        } else {
            this._frame.ease({scale_x: 0.96, scale_y: 0.96, duration: 160, mode: Clutter.AnimationMode.EASE_IN_QUAD});
            this._backdrop.ease({opacity: 0, duration: 160, mode: Clutter.AnimationMode.EASE_IN_QUAD,
                onComplete: () => this._backdrop.hide()});
        }
        this.onToggled?.(false);
    }

    // The glass colour of the launcher follows the bar's (Settings > MAN Bar).
    setTint(css) {
        this._panel.set_style(css ? `background-color: ${css};` : null);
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

    // Enter: the first app; after a space, the sum in Calculator or the search in PCD.
    _activate() {
        if (this._mode === 'math') {
            const sum = this._sum;
            this.close();
            Util.spawn(['gnome-calculator', '--equation', sum.equation.replace(/%/g, ' mod ')]);
        } else if (this._mode === 'web') {
            this._openWeb(SEARCH_URL + encodeURIComponent(this._webQuery));
        } else if (this._first) {
            this._launch(this._first);
        } else if (this._firstFile) {
            this._firstFile();
        }
    }

    _openWeb(url) {
        this.close();
        const browser = Shell.AppSystem.get_default().lookup_app(BROWSER_ID);
        const context = global.create_app_launch_context(0, -1);
        try {
            if (browser)
                browser.get_app_info().launch_uris([url], context);
            else
                Gio.AppInfo.launch_default_for_uri(url, context);
        } catch (e) {
            console.warn(`MAN Launcher: cannot open ${url}: ${e.message}`);
        }
    }

    // After a space: a sum shows its answer, anything else searches the web.
    _rebuildSpecial(text) {
        this._content.destroy_all_children();
        this._first = null;
        this._sum = calculate(text);
        if (this._sum) {
            this._mode = 'math';
            this._cancelWeb();
            const card = new St.BoxLayout({style_class: 'man-launcher-answer',
                orientation: Clutter.Orientation.VERTICAL});
            card.add_child(new St.Label({text: text.trim(), style_class: 'man-launcher-answer-sum'}));
            card.add_child(new St.Label({text: `= ${this._sum.value}`, style_class: 'man-launcher-answer-value'}));
            card.add_child(new St.Label({text: t('Press Enter to open it in Calculator'),
                style_class: 'man-launcher-answer-hint'}));
            this._content.add_child(card);
            return;
        }
        this._mode = 'web';
        this._cancelFiles();
        this._webQuery = text;
        const open = this._webRow('system-search-symbolic',
            t('Search the web for “%s”').replace('%s', text), 'PCD',
            () => this._openWeb(SEARCH_URL + encodeURIComponent(text)));
        open.add_style_class_name('man-launcher-web-main');
        this._content.add_child(open);
        this._webList = new St.BoxLayout({orientation: Clutter.Orientation.VERTICAL});
        this._content.add_child(this._webList);
        this._webList.add_child(new St.Label({text: t('Searching the web…'), style_class: 'man-launcher-web-status'}));
        this._queueWeb(text);
    }

    _webRow(icon, title, subtitle, onClick, snippet = '') {
        const box = new St.BoxLayout({orientation: Clutter.Orientation.VERTICAL, x_expand: true});
        const top = new St.BoxLayout({style_class: 'man-launcher-web-top'});
        top.add_child(new St.Icon({...typeof icon === 'string' ? {icon_name: icon} : {gicon: icon}, icon_size: 16, y_align: Clutter.ActorAlign.CENTER}));
        const label = new St.Label({text: title, style_class: 'man-launcher-web-title', x_expand: true});
        label.clutter_text.ellipsize = Pango.EllipsizeMode.END;
        top.add_child(label);
        box.add_child(top);
        const sub = new St.Label({text: subtitle, style_class: 'man-launcher-web-url'});
        sub.clutter_text.ellipsize = Pango.EllipsizeMode.END;
        box.add_child(sub);
        if (snippet) {
            const text = new St.Label({text: snippet, style_class: 'man-launcher-web-snippet'});
            text.clutter_text.line_wrap = true;
            text.clutter_text.ellipsize = Pango.EllipsizeMode.END;
            box.add_child(text);
        }
        const row = new St.Button({style_class: 'man-launcher-web-row', child: box, can_focus: true,
            x_expand: true, x_align: Clutter.ActorAlign.FILL});
        row.connect('clicked', onClick);
        return row;
    }

    _cancelWeb() {
        if (this._webTimeout) {
            GLib.source_remove(this._webTimeout);
            this._webTimeout = 0;
        }
        this._webCancel?.cancel();
        this._webCancel = null;
    }

    // Waits until typing pauses, then asks DuckDuckGo.
    _queueWeb(text) {
        this._cancelWeb();
        this._webTimeout = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 350, () => {
            this._webTimeout = 0;
            this._fetchWeb(text);
            return GLib.SOURCE_REMOVE;
        });
    }

    _getJson(url, cancel) {
        this._session ??= new Soup.Session({user_agent: USER_AGENT, timeout: 12});
        const message = Soup.Message.new('GET', url);
        return new Promise(resolve => {
            this._session.send_and_read_async(message, GLib.PRIORITY_DEFAULT, cancel, (session, res) => {
                try {
                    const bytes = session.send_and_read_finish(res);
                    resolve(message.get_status() === Soup.Status.OK
                        ? JSON.parse(new TextDecoder().decode(bytes.get_data())) : null);
                } catch {
                    resolve(null);
                }
            });
        });
    }

    // Search suggestions (DuckDuckGo) and matching Wikipedia articles.
    async _fetchWeb(text) {
        const cancel = new Gio.Cancellable();
        this._webCancel = cancel;
        const lang = wikiLanguage();
        const wikiUrl = l => `https://${l}.wikipedia.org/w/rest.php/v1/search/page?limit=5&q=${encodeURIComponent(text)}`;
        let [suggest, wiki] = await Promise.all([
            this._getJson(SUGGEST_URL + encodeURIComponent(text), cancel),
            this._getJson(wikiUrl(lang), cancel),
        ]);
        let wikiLang = lang;
        if (!cancel.is_cancelled() && lang !== 'en' && !wiki?.pages?.length) {
            wiki = await this._getJson(wikiUrl('en'), cancel);
            wikiLang = 'en';
        }
        if (cancel.is_cancelled() || this._webQuery !== text || this._mode !== 'web' || !this._webList)
            return;
        this._webCancel = null;
        this._webList.destroy_all_children();
        const suggestions = (Array.isArray(suggest?.[1]) ? suggest[1] : [])
            .filter(q => typeof q === 'string' && q.toLowerCase() !== text.toLowerCase()).slice(0, 5);
        const pages = (wiki?.pages ?? []).slice(0, 5);
        if (!suggest && !wiki) {
            this._webList.add_child(new St.Label({text: t('Web results could not be loaded'),
                style_class: 'man-launcher-web-status'}));
            return;
        }
        if (suggestions.length) {
            this._webList.add_child(new St.Label({text: t('Suggestions'), style_class: 'man-launcher-section'}));
            for (const q of suggestions) {
                this._webList.add_child(this._webRow('system-search-symbolic', q, 'DuckDuckGo',
                    () => this._openWeb(SEARCH_URL + encodeURIComponent(q))));
            }
        }
        if (pages.length) {
            this._webList.add_child(new St.Label({text: 'Wikipedia', style_class: 'man-launcher-section'}));
            for (const page of pages) {
                const url = `https://${wikiLang}.wikipedia.org/wiki/${encodeURIComponent(page.key)}`;
                this._webList.add_child(this._webRow('web-browser-symbolic', page.title,
                    `${wikiLang}.wikipedia.org/wiki/${page.key}`, () => this._openWeb(url),
                    stripTags(page.description || page.excerpt)));
            }
        }
        if (!suggestions.length && !pages.length) {
            this._webList.add_child(new St.Label({text: t('No Results'), style_class: 'man-launcher-web-status'}));
        }
    }

    _cancelFiles() {
        if (this._filesTimeout) {
            GLib.source_remove(this._filesTimeout);
            this._filesTimeout = 0;
        }
        this._filesCancel?.cancel();
        this._filesCancel = null;
    }

    // Files: asked from Files (Nautilus) through its search provider, which uses the
    // system's file index, like the Activities search does.
    _queueFiles(query, haveApps) {
        this._cancelFiles();
        if (query.length < 2) {
            if (!haveApps)
                this._noResults();
            return;
        }
        this._filesTimeout = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 200, () => {
            this._filesTimeout = 0;
            this._fetchFiles(query, haveApps);
            return GLib.SOURCE_REMOVE;
        });
    }

    _callFiles(method, params, cancel) {
        return new Promise(resolve => {
            Gio.DBus.session.call('org.gnome.Nautilus', '/org/gnome/Nautilus/SearchProvider',
                'org.gnome.Shell.SearchProvider2', method, params, null, Gio.DBusCallFlags.NONE,
                5000, cancel, (conn, res) => {
                    try {
                        resolve(conn.call_finish(res));
                    } catch {
                        resolve(null);
                    }
                });
        });
    }

    async _fetchFiles(query, haveApps) {
        const cancel = new Gio.Cancellable();
        this._filesCancel = cancel;
        const terms = query.split(/\s+/).filter(w => w);
        const ids = (await this._callFiles('GetInitialResultSet',
            new GLib.Variant('(as)', [terms]), cancel))?.deepUnpack()[0] ?? [];
        let metas = [];
        if (ids.length && !cancel.is_cancelled()) {
            const reply = await this._callFiles('GetResultMetas',
                new GLib.Variant('(as)', [ids.slice(0, 6)]), cancel);
            metas = (reply?.deepUnpack()[0] ?? []).map(m => ({
                id: m.id?.unpack(),
                name: m.name?.unpack(),
                description: m.description?.unpack(),
                icon: m.icon ?? null,
                gicon: m.gicon?.unpack(),
            })).filter(m => m.id);
        }
        if (cancel.is_cancelled() || !this._filesList)
            return;
        this._filesCancel = null;
        if (!metas.length) {
            if (!haveApps)
                this._noResults();
            return;
        }
        this._filesList.add_child(new St.Label({text: t('Files'), style_class: 'man-launcher-section'}));
        metas.forEach((meta, i) => {
            const open = () => {
                this.close();
                Gio.DBus.session.call('org.gnome.Nautilus', '/org/gnome/Nautilus/SearchProvider',
                    'org.gnome.Shell.SearchProvider2', 'ActivateResult',
                    new GLib.Variant('(sasu)', [meta.id, terms, global.get_current_time()]),
                    null, Gio.DBusCallFlags.NONE, -1, null, null);
            };
            let gicon = null;
            try {
                if (meta.icon)
                    gicon = Gio.Icon.deserialize(meta.icon);
                else if (meta.gicon)
                    gicon = Gio.icon_new_for_string(meta.gicon);
            } catch {}
            const row = this._webRow('text-x-generic-symbolic', meta.name ?? meta.id,
                (meta.description ?? '').replace(GLib.get_home_dir(), '~'), open);
            if (gicon) {
                const icon = row.child.get_first_child().get_first_child();
                icon.gicon = gicon;
                icon.icon_size = 24;
            }
            this._filesList.add_child(row);
            if (i === 0)
                this._firstFile = open;
        });
    }

    _noResults() {
        this._filesList?.add_child(new St.Label({text: t('No Results'), style_class: 'man-launcher-empty',
            x_align: Clutter.ActorAlign.CENTER}));
    }

    _setModeIcon(raw) {
        const after = raw.startsWith(' ') ? raw.trim() : null;
        this._ghost.visible = raw.length > 0 && !raw.trim();
        let icon = 'view-app-grid-symbolic';
        if (after !== null)
            icon = after && calculate(after) ? 'accessories-calculator-symbolic' : 'web-browser-symbolic';
        else if (raw.trim())
            icon = 'system-search-symbolic';
        this._modeIcon.icon_name = icon;
    }

    _rebuild() {
        const raw = this._entry.text;
        this._setModeIcon(raw);
        if (raw.startsWith(' ') && raw.trim()) {
            this._rebuildSpecial(raw.trim());
            return;
        }
        this._mode = null;
        this._cancelWeb();
        this._cancelFiles();
        this._webList = null;
        this._filesList = null;
        this._firstFile = null;
        this._content.destroy_all_children();
        this._first = null;
        const all = this._apps();
        const query = plain(this._entry.text.trim());

        if (query) {
            const found = all.filter(a => plain(a.name).includes(query) ||
                (a.info.get_keywords?.() ?? []).some(k => plain(k).includes(query)) ||
                plain(a.info.get_generic_name() ?? '').includes(query));
            found.sort((a, b) => Number(!plain(a.name).startsWith(query)) -
                Number(!plain(b.name).startsWith(query)));
            if (found.length) {
                this._content.add_child(new St.Label({text: t('Applications'), style_class: 'man-launcher-section'}));
                this._addGrid(found.map(a => a.app));
            }
            this._addActions(all, query);
            this._filesList = new St.BoxLayout({orientation: Clutter.Orientation.VERTICAL});
            this._content.add_child(this._filesList);
            this._queueFiles(query, found.length > 0);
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

    // What Satchels offer by name, like "New Note".
    _addActions(all, query) {
        if (query.length < 2)
            return;
        let n = 0;
        for (const {app, info, name} of all) {
            if (!info.get_string?.('X-Satchel'))
                continue;
            for (const id of info.list_actions()) {
                const title = info.get_action_name(id);
                if (n === 5 || !plain(title ?? '').includes(query))
                    continue;
                n++;
                this._content.add_child(this._webRow(info.get_icon(), title, name, () => {
                    this.close();
                    app.launch_action(id, 0, -1);
                }));
            }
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
