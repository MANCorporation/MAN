// MAN Bar status pills: what is playing (tinted with the colour of its cover), alarms,
// timers and the stopwatch from Clocks, and screen recording.
//
// Every pill is a capsule with a soft glow of its own colour from below; numbers use
// tabular figures so a running time does not jiggle.
import Clutter from 'gi://Clutter';
import GdkPixbuf from 'gi://GdkPixbuf';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import Soup from 'gi://Soup?version=3.0';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import {Slider} from 'resource:///org/gnome/shell/ui/slider.js';

const MPRIS_PREFIX = 'org.mpris.MediaPlayer2.';
// The player a web engine (WebKit) makes by itself for a page's audio or video:
// org.mpris.MediaPlayer2.APP-ID.Sandboxed.instance-N. An app that also has its own,
// proper player (like Verse) shows only once, with its own.
const WEB_ENGINE_PLAYER = /^org\.mpris\.MediaPlayer2\.(.+?)\.(?:Sandboxed\.)?instance[-_]?\d+$/;
const CLOCKS_ID = 'org.gnome.clocks';
const CLOCKS_PATH = '/com/man/Clocks';
const CLOCKS_IFACE = 'com.man.Clocks1';
// An alarm shows in the bar when it rings within this many hours.
const ALARM_AHEAD_HOURS = 12;

let iconDir = null;
export function setIconDir(path) {
    iconDir = path;
}
function ownIcon(name) {
    return Gio.FileIcon.new(Gio.File.new_for_path(`${iconDir}/${name}-symbolic.svg`));
}

// "8:42", "1:05:09"
export function formatSeconds(total) {
    total = Math.max(0, Math.floor(total));
    const h = Math.floor(total / 3600), m = Math.floor(total / 60) % 60, s = total % 60;
    return h ? `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
        : `${m}:${String(s).padStart(2, '0')}`;
}

// The glow of a pill in colour [r, g, b]: dark at the top, the colour at the bottom.
export function glowStyle([r, g, b], strength = 1) {
    const a = v => (v * strength).toFixed(2);
    return `background-gradient-direction: vertical; background-gradient-start: rgba(${r}, ${g}, ${b}, ${a(0.10)}); ` +
        `background-gradient-end: rgba(${r}, ${g}, ${b}, ${a(0.55)}); border-color: rgba(${r}, ${g}, ${b}, ${a(0.70)});`;
}

export function makePill(styleClass, iconGicon, accessibleName) {
    const actor = new St.Button({
        style_class: `man-bar-pill man-bar-status ${styleClass}`,
        visible: false,
        can_focus: true,
        accessible_name: accessibleName,
    });
    const box = new St.BoxLayout({style_class: 'man-bar-pill-box'});
    const icon = new St.Icon({style_class: 'man-bar-status-icon', gicon: iconGicon});
    const label = new St.Label({style_class: 'man-bar-status-time', y_align: Clutter.ActorAlign.CENTER});
    box.add_child(icon);
    box.add_child(label);
    actor.set_child(box);
    return {actor, icon, label};
}

// Text from MAN's Settings catalog, else the Shell's.
function t(s) {
    const m = GLib.dgettext('man-settings', s);
    return m !== s ? m : GLib.dgettext('gnome-shell', s);
}

function openClocks() {
    const app = Shell.AppSystem.get_default().lookup_app(`${CLOCKS_ID}.desktop`);
    app?.activate();
}

// ---------------------------------------------------------------- what is playing

// The most vivid colour of a picture: pixels grouped by hue, weighted by how colourful
// and bright they are; the heaviest group wins. Grey pictures give a calm slate blue.
function vividColor(path) {
    let pix;
    try {
        pix = GdkPixbuf.Pixbuf.new_from_file_at_scale(path, 32, 32, false);
    } catch {
        return null;
    }
    const n = pix.get_n_channels(), stride = pix.get_rowstride(), data = pix.get_pixels();
    const buckets = Array.from({length: 12}, () => ({w: 0, r: 0, g: 0, b: 0}));
    for (let y = 0; y < pix.get_height(); y++) {
        for (let x = 0; x < pix.get_width(); x++) {
            const i = y * stride + x * n;
            if (n === 4 && data[i + 3] < 128)
                continue;
            const r = data[i] / 255, g = data[i + 1] / 255, b = data[i + 2] / 255;
            const max = Math.max(r, g, b), min = Math.min(r, g, b);
            const v = max, s = max ? (max - min) / max : 0;
            if (v < 0.18 || s < 0.2)
                continue;
            let h;
            if (max === min)
                h = 0;
            else if (max === r)
                h = ((g - b) / (max - min) + 6) % 6;
            else if (max === g)
                h = (b - r) / (max - min) + 2;
            else
                h = (r - g) / (max - min) + 4;
            const k = buckets[Math.floor(h * 2) % 12];
            const w = s * s * v;
            k.w += w;
            k.r += r * w;
            k.g += g * w;
            k.b += b * w;
        }
    }
    const best = buckets.reduce((a, c) => c.w > a.w ? c : a);
    if (best.w < 0.6)
        return [120, 140, 175];
    // Bright and colourful enough to glow on navy.
    const [r, g, b] = [best.r / best.w, best.g / best.w, best.b / best.w];
    const max = Math.max(r, g, b), min = Math.min(r, g, b);
    let h;
    if (max === min)
        h = 0;
    else if (max === r)
        h = ((g - b) / (max - min) + 6) % 6;
    else if (max === g)
        h = (b - r) / (max - min) + 2;
    else
        h = (r - g) / (max - min) + 4;
    const s = Math.min(0.9, Math.max(0.6, (max - min) / max)), v = 0.95;
    // HSV back to RGB
    const c = v * s, x = c * (1 - Math.abs(h % 2 - 1)), m = v - c;
    const [r1, g1, b1] = [[c, x, 0], [x, c, 0], [0, c, x], [0, x, c], [x, 0, c], [c, 0, x]][Math.floor(h) % 6];
    return [r1, g1, b1].map(k => Math.round((k + m) * 255));
}

/**
 * The same rule for the media cards in the date menu: an app that has its own player
 * (Verse) is shown once, not a second time for the player WebKit makes for its page.
 * Returns the function that puts GNOME's list back.
 */
export function hideDuplicatePlayers() {
    const view = Main.panel.statusArea.dateMenu?._messageList?._messageView;
    if (typeof view?._addPlayer !== 'function' || !view._playerToMessage || !view._mediaSource?._players)
        return () => {};
    const hidden = new Set();
    const isDuplicate = player => {
        const app = WEB_ENGINE_PLAYER.exec(player._busName ?? '')?.[1];
        return !!app && [...view._mediaSource._players.values()].some(other =>
            other !== player && !WEB_ENGINE_PLAYER.test(other._busName ?? '') &&
            other._mprisProxy?.DesktopEntry === app);
    };
    const add = view._addPlayer, remove = view._removePlayer;
    const hideShown = () => {
        for (const player of [...view._playerToMessage.keys()]) {
            if (isDuplicate(player)) {
                remove.call(view, player);
                hidden.add(player);
            }
        }
    };
    view._addPlayer = function (player) {
        if (isDuplicate(player)) {
            hidden.add(player);
            return;
        }
        add.call(this, player);
        hideShown(); // the app's own player came after the page's
    };
    view._removePlayer = function (player) {
        if (hidden.delete(player))
            return;
        if (this._playerToMessage.has(player))
            remove.call(this, player);
    };
    hideShown();
    return () => {
        delete view._addPlayer;
        delete view._removePlayer;
        for (const player of hidden) {
            if (player.canPlay)
                view._addPlayer(player);
        }
        hidden.clear();
    };
}

export class MediaPill {
    constructor() {
        this.actor = new St.Button({
            style_class: 'man-bar-pill man-bar-media',
            visible: false,
            can_focus: true,
            accessible_name: 'Media',
        });
        const box = new St.BoxLayout({style_class: 'man-bar-pill-box'});
        this._cover = new St.Bin({style_class: 'man-bar-media-cover', y_align: Clutter.ActorAlign.CENTER});
        this._fallback = new St.Icon({style_class: 'man-bar-media-app', icon_size: 22});
        this._title = new St.Label({style_class: 'man-bar-media-title', y_align: Clutter.ActorAlign.CENTER});
        this._title.clutter_text.ellipsize = 3; // Pango.EllipsizeMode.END
        box.add_child(this._cover);
        box.add_child(this._title);
        this.actor.set_child(box);
        // A click opens the small player; a middle click plays or pauses straight away.
        this.actor.button_mask = St.ButtonMask.PRIMARY | St.ButtonMask.MIDDLE;
        this.actor.connect('clicked', (_a, button) => {
            if (button === Clutter.BUTTON_MIDDLE)
                this._call('PlayPause');
            else if (this._player)
                this.menu.toggle();
        });
        this._buildPlayer();

        this._cacheDir = `${GLib.get_user_cache_dir()}/man-bar/covers`;
        GLib.mkdir_with_parents(this._cacheDir, 0o700);
        this._colors = new Map();
        this._downloads = new Set();
        this._players = new Map();
        this._apps = new Map();
        this._entries = new Map();
        this._bus = Gio.DBus.session;
        this._watch = this._bus.signal_subscribe('org.freedesktop.DBus', 'org.freedesktop.DBus',
            'NameOwnerChanged', '/org/freedesktop/DBus', null, Gio.DBusSignalFlags.NONE,
            (_c, _s, _p, _i, _sig, params) => {
                const [name, , owner] = params.deep_unpack();
                if (!name.startsWith(MPRIS_PREFIX))
                    return;
                if (owner)
                    this._add(name);
                else
                    this._remove(name);
            });
        this._bus.call('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'ListNames',
            null, null, Gio.DBusCallFlags.NONE, -1, null, (bus, res) => {
                try {
                    const [names] = bus.call_finish(res).deep_unpack();
                    names.filter(n => n.startsWith(MPRIS_PREFIX)).forEach(n => this._add(n));
                } catch {
                }
            });
    }

    _add(name) {
        if (this._players.has(name))
            return;
        Gio.DBusProxy.new(this._bus, Gio.DBusProxyFlags.GET_INVALIDATED_PROPERTIES, null, name,
            '/org/mpris/MediaPlayer2', 'org.mpris.MediaPlayer2.Player', null, (_o, res) => {
                let proxy;
                try {
                    proxy = Gio.DBusProxy.new_finish(res);
                } catch {
                    return;
                }
                if (!this._bus)
                    return;
                this._players.set(name, proxy);
                proxy.connect('g-properties-changed', () => this._update());
                // A jump in the song (the player tells; Position itself is never announced).
                proxy.connect('g-signal', (_p, _sender, signal, params) => {
                    if (signal === 'Seeked' && proxy === this._player) {
                        this._setPosition(Number(params.deep_unpack()[0]) / 1e6);
                        this._drawPosition();
                    }
                });
                this._update();
            });
        // The player's app, for its icon when there is no cover.
        this._bus.call(name, '/org/mpris/MediaPlayer2', 'org.freedesktop.DBus.Properties', 'Get',
            new GLib.Variant('(ss)', ['org.mpris.MediaPlayer2', 'DesktopEntry']), null,
            Gio.DBusCallFlags.NONE, -1, null, (bus, res) => {
                try {
                    const entry = bus.call_finish(res).deep_unpack()[0].unpack();
                    this._entries.set(name, entry);
                    this._update();
                    const app = Shell.AppSystem.get_default().lookup_app(`${entry}.desktop`) ??
                        Shell.AppSystem.get_default().lookup_desktop_wmclass(entry);
                    if (app && this._bus) {
                        this._apps.set(name, app);
                        this._update();
                    }
                } catch {
                }
            });
    }

    _remove(name) {
        this._players.delete(name);
        this._apps.delete(name);
        this._entries.delete(name);
        this._update();
    }

    // A local file for the cover: file:// as it is, http(s):// downloaded once.
    _coverPath(url) {
        if (url.startsWith('file://'))
            return Gio.File.new_for_uri(url).get_path();
        if (!/^https?:\/\//.test(url))
            return null;
        const path = `${this._cacheDir}/${GLib.compute_checksum_for_string(GLib.ChecksumType.SHA1, url, -1)}`;
        if (GLib.file_test(path, GLib.FileTest.EXISTS))
            return path;
        if (!this._downloads.has(url)) {
            this._downloads.add(url);
            this._session ??= new Soup.Session({timeout: 15, user_agent: 'MAN-Bar/1.0 (cover art)'});
            const msg = Soup.Message.new('GET', url);
            if (msg) {
                this._session.send_and_read_async(msg, GLib.PRIORITY_LOW, null, (s, res) => {
                    try {
                        const bytes = s.send_and_read_finish(res);
                        if (msg.get_status() === Soup.Status.OK && bytes.get_size() < 8 * 1024 * 1024) {
                            GLib.file_set_contents(path, bytes.get_data());
                            this._update();
                        }
                    } catch {
                    }
                });
            }
        }
        return null;
    }

    _update() {
        if (!this._bus)
            return;
        // A playing player first, else a paused one.
        let best = null, bestName = null;
        const ownPlayers = new Set([...this._entries].filter(([n]) => !WEB_ENGINE_PLAYER.test(n)).map(([, e]) => e));
        for (const [name, proxy] of this._players) {
            if (ownPlayers.has(WEB_ENGINE_PLAYER.exec(name)?.[1]))
                continue;
            const status = proxy.get_cached_property('PlaybackStatus')?.unpack();
            if (status === 'Playing') {
                best = proxy;
                bestName = name;
                break;
            }
            if (status === 'Paused' && !best) {
                best = proxy;
                bestName = name;
            }
        }
        this._player = best;
        this._playerName = bestName;
        if (!best || this.enabled === false) {
            this.menu.close();
            this.actor.hide();
            return;
        }
        const meta = best.get_cached_property('Metadata')?.deep_unpack() ?? {};
        const title = meta['xesam:title']?.unpack?.() ?? '';
        const artists = meta['xesam:artist']?.deep_unpack?.() ?? [];
        const art = meta['mpris:artUrl']?.unpack?.() ?? '';
        this._title.text = title || artists.join(', ') || 'Playing';
        this.actor.accessible_name = [title, ...artists].filter(Boolean).join(', ') || 'Media';

        const path = art ? this._coverPath(art) : null;
        const app = this._apps.get(bestName);
        let colorKey = null;
        if (path) {
            this._cover.set_child(null);
            this._cover.set_style(`background-image: url("file://${path.replace(/"/g, '\\"')}");`);
            this._cover.add_style_class_name('has-art');
            colorKey = path;
        } else {
            this._cover.set_style(null);
            this._cover.remove_style_class_name('has-art');
            this._fallback.gicon = app?.get_icon() ?? null;
            if (!app)
                this._fallback.icon_name = 'audio-x-generic-symbolic';
            this._cover.set_child(this._fallback);
            const file = this._iconFile(app);
            colorKey = file;
        }
        let color = colorKey ? this._colors.get(colorKey) : null;
        if (colorKey && color === undefined) {
            color = vividColor(colorKey);
            this._colors.set(colorKey, color);
            if (this._colors.size > 64)
                this._colors.delete(this._colors.keys().next().value);
        }
        color ??= [120, 140, 175];
        this._color = color;
        this._coverFile = path;
        this._app = app;
        const playing = best.get_cached_property('PlaybackStatus')?.unpack() === 'Playing';
        this.actor.set_style(glowStyle(color, playing ? 1 : 0.55));
        if (playing)
            this.actor.remove_style_pseudo_class('paused');
        else
            this.actor.add_style_pseudo_class('paused');
        this.actor.show();
        if (this.menu.isOpen)
            this._syncPlayer();
    }

    // The file of an app's icon, for its colour.
    _iconFile(app) {
        const gicon = app?.get_icon();
        if (!gicon)
            return null;
        if (gicon instanceof Gio.FileIcon)
            return gicon.get_file().get_path();
        try {
            const theme = new St.IconTheme();
            return theme.lookup_by_gicon(gicon, 64, 0)?.get_filename() ?? null;
        } catch {
            return null;
        }
    }

    // ------------------------------------------------ the small player

    _buildPlayer() {
        this.menu = new PopupMenu.PopupMenu(this.actor, 0.5, St.Side.TOP);
        this.menu.actor.add_style_class_name('man-bar-player-menu');
        this.menu.actor.hide();
        Main.uiGroup.add_child(this.menu.actor);
        Main.panel.menuManager.addMenu(this.menu);
        this.menu.connect('open-state-changed', (_m, open) => {
            if (open) {
                // The pill keeps its width while the player is open (a longer or shorter
                // song name is cut off instead), so the player does not jump sideways.
                this.actor.set_width(this.actor.width);
                this.actor.add_style_pseudo_class('checked');
                this._syncPlayer();
                this._pollPosition();
                this._tick = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 250, () => {
                    // Ask the player once a second, count by ourselves in between.
                    if (++this._ticks % 4 === 0)
                        this._pollPosition();
                    this._drawPosition();
                    return GLib.SOURCE_CONTINUE;
                });
                this._ticks = 0;
            } else {
                this.actor.set_width(-1);
                this.actor.remove_style_pseudo_class('checked');
                this._stopTick();
            }
        });

        const ui = this._ui = {};
        const vertical = Clutter.Orientation.VERTICAL;
        ui.box = new St.BoxLayout({style_class: 'man-bar-player', orientation: vertical});

        // The cover and the song; a click brings the player's window.
        ui.head = new St.Button({style_class: 'man-bar-player-head', can_focus: true, x_expand: true});
        const head = new St.BoxLayout({style_class: 'man-bar-player-head-box'});
        ui.cover = new St.Bin({style_class: 'man-bar-player-cover', y_align: Clutter.ActorAlign.CENTER});
        ui.coverIcon = new St.Icon({icon_size: 44});
        const text = new St.BoxLayout({orientation: vertical, y_align: Clutter.ActorAlign.CENTER, x_expand: true});
        ui.title = new St.Label({style_class: 'man-bar-player-title'});
        ui.artist = new St.Label({style_class: 'man-bar-player-artist'});
        const source = new St.BoxLayout({style_class: 'man-bar-player-source'});
        ui.appIcon = new St.Icon({icon_size: 14, y_align: Clutter.ActorAlign.CENTER});
        ui.appName = new St.Label({y_align: Clutter.ActorAlign.CENTER});
        for (const l of [ui.title, ui.artist, ui.appName])
            l.clutter_text.ellipsize = 3; // Pango.EllipsizeMode.END
        source.add_child(ui.appIcon);
        source.add_child(ui.appName);
        text.add_child(ui.title);
        text.add_child(ui.artist);
        text.add_child(source);
        head.add_child(ui.cover);
        head.add_child(text);
        ui.head.set_child(head);
        ui.head.connect('clicked', () => {
            this.menu.close();
            this._raise();
        });

        // Where in the song: drag or click to jump.
        ui.slider = new Slider(0);
        ui.slider.add_style_class_name('man-bar-player-slider');
        ui.slider.accessible_name = t('Position');
        ui.slider.connect('drag-begin', () => {
            this._dragging = true;
        });
        ui.slider.connect('drag-end', () => {
            this._dragging = false;
            this._seekTo(ui.slider.value * this._length);
        });
        ui.slider.connect('notify::value', () => {
            if (this._settingSlider)
                return;
            if (this._dragging)
                this._drawTimes(ui.slider.value * this._length);
            else
                this._seekTo(ui.slider.value * this._length);
        });
        const times = new St.BoxLayout({style_class: 'man-bar-player-times'});
        ui.elapsed = new St.Label({style_class: 'man-bar-player-time', x_expand: true});
        ui.remaining = new St.Label({style_class: 'man-bar-player-time'});
        times.add_child(ui.elapsed);
        times.add_child(ui.remaining);

        // Previous, play or pause, next.
        const controls = new St.BoxLayout({style_class: 'man-bar-player-controls', x_align: Clutter.ActorAlign.CENTER});
        const button = (icon, name, cls, method) => {
            const b = new St.Button({style_class: `man-bar-player-button ${cls}`, can_focus: true, accessible_name: name,
                child: new St.Icon({icon_name: icon})});
            b.connect('clicked', () => this._call(method));
            controls.add_child(b);
            return b;
        };
        ui.prev = button('media-skip-backward-symbolic', t('Previous'), 'side', 'Previous');
        ui.play = button('media-playback-start-symbolic', t('Play'), 'main', 'PlayPause');
        ui.next = button('media-skip-forward-symbolic', t('Next'), 'side', 'Next');

        ui.box.add_child(ui.head);
        ui.box.add_child(ui.slider);
        ui.box.add_child(times);
        ui.box.add_child(controls);
        this.menu.box.add_child(ui.box);
    }

    _call(method, params = null) {
        if (!this._player)
            return;
        this._player.call(method, params, Gio.DBusCallFlags.NONE, -1, null, (p, res) => {
            try {
                p.call_finish(res);
            } catch {
            }
        });
    }

    _raise() {
        if (!this._playerName)
            return;
        this._bus.call(this._playerName, '/org/mpris/MediaPlayer2', 'org.mpris.MediaPlayer2', 'Raise',
            null, null, Gio.DBusCallFlags.NONE, 2000, null, (bus, res) => {
                try {
                    bus.call_finish(res);
                } catch {
                    this._app?.activate();
                }
            });
    }

    _syncPlayer() {
        const p = this._player, ui = this._ui;
        if (!p)
            return;
        const prop = k => p.get_cached_property(k)?.deep_unpack();
        const meta = p.get_cached_property('Metadata')?.deep_unpack() ?? {};
        const get = k => meta[k]?.deep_unpack?.();
        const title = get('xesam:title') ?? '';
        const artists = get('xesam:artist') ?? [];
        const album = get('xesam:album') ?? '';
        ui.title.text = title || this._app?.get_name() || '';
        ui.artist.text = [artists.join(', '), album].filter(Boolean).join(' — ');
        ui.artist.visible = !!ui.artist.text;
        ui.appName.text = this._app?.get_name() ?? '';
        ui.appIcon.gicon = this._app?.get_icon() ?? null;
        ui.appIcon.visible = !!this._app;
        this._trackId = get('mpris:trackid') ?? null;
        const length = Number(get('mpris:length') ?? 0) / 1e6;
        if (length !== this._length) {
            this._length = length;
            this._pollPosition();
        }

        if (this._coverFile) {
            ui.cover.set_child(null);
            ui.cover.set_style(`background-image: url("file://${this._coverFile.replace(/"/g, '\\"')}");`);
            ui.cover.add_style_class_name('has-art');
        } else {
            ui.cover.set_style(null);
            ui.cover.remove_style_class_name('has-art');
            ui.coverIcon.gicon = this._app?.get_icon() ?? Gio.ThemedIcon.new('audio-x-generic-symbolic');
            ui.cover.set_child(ui.coverIcon);
        }

        const [r, g, b] = this._color ?? [120, 140, 175];
        ui.box.set_style(`background-gradient-direction: vertical; ` +
            `background-gradient-start: rgba(${r}, ${g}, ${b}, 0.42); background-gradient-end: rgba(${r}, ${g}, ${b}, 0.06);`);
        ui.slider.set_style(`-barlevel-active-background-color: rgb(${r}, ${g}, ${b}); ` +
            `-barlevel-overdrive-color: rgb(${r}, ${g}, ${b});`);
        ui.play.set_style(`box-shadow: 0 2px 14px rgba(${r}, ${g}, ${b}, 0.55);`);

        const playing = prop('PlaybackStatus') === 'Playing';
        this._playing = playing;
        ui.play.child.icon_name = playing ? 'media-playback-pause-symbolic' : 'media-playback-start-symbolic';
        ui.play.accessible_name = playing ? t('Pause') : t('Play');
        ui.prev.reactive = prop('CanGoPrevious') !== false;
        ui.next.reactive = prop('CanGoNext') !== false;
        ui.prev.opacity = ui.prev.reactive ? 255 : 90;
        ui.next.opacity = ui.next.reactive ? 255 : 90;
        this._canSeek = prop('CanSeek') !== false && this._length > 0;
        ui.slider.reactive = this._canSeek;
        this._drawPosition();
    }

    _setPosition(seconds) {
        this._posBase = seconds;
        this._posAt = GLib.get_monotonic_time();
    }

    _pollPosition() {
        const name = this._playerName;
        if (!name || !this.menu.isOpen)
            return;
        this._bus.call(name, '/org/mpris/MediaPlayer2', 'org.freedesktop.DBus.Properties', 'Get',
            new GLib.Variant('(ss)', ['org.mpris.MediaPlayer2.Player', 'Position']), null,
            Gio.DBusCallFlags.NONE, 1000, null, (bus, res) => {
                try {
                    const pos = bus.call_finish(res).deep_unpack()[0].deep_unpack();
                    if (name === this._playerName) {
                        this._setPosition(Number(pos) / 1e6);
                        this._drawPosition();
                    }
                } catch {
                }
            });
    }

    // Now in the song: the last known place, plus the time since if it plays.
    _now() {
        if (this._posBase === undefined)
            return 0;
        let now = this._posBase;
        if (this._playing)
            now += (GLib.get_monotonic_time() - this._posAt) / 1e6;
        return this._length > 0 ? Math.min(now, this._length) : now;
    }

    _drawPosition() {
        if (!this.menu.isOpen || this._dragging)
            return;
        const now = this._now();
        this._settingSlider = true;
        this._ui.slider.value = this._length > 0 ? now / this._length : 0;
        this._settingSlider = false;
        this._drawTimes(now);
    }

    _drawTimes(now) {
        const ui = this._ui;
        const known = this._length > 0;
        ui.slider.visible = known;
        ui.elapsed.text = formatSeconds(now);
        ui.remaining.text = known ? `−${formatSeconds(this._length - now)}` : '';
    }

    _seekTo(seconds) {
        if (!this._canSeek)
            return;
        seconds = Math.max(0, Math.min(seconds, this._length - 0.5));
        const us = Math.round(seconds * 1e6);
        if (this._trackId && this._trackId !== '/org/mpris/MediaPlayer2/TrackList/NoTrack')
            this._call('SetPosition', new GLib.Variant('(ox)', [this._trackId, us]));
        else
            this._call('Seek', new GLib.Variant('(x)', [Math.round((seconds - this._now()) * 1e6)]));
        this._setPosition(seconds);
        this._drawTimes(seconds);
    }

    _stopTick() {
        if (this._tick)
            GLib.source_remove(this._tick);
        this._tick = 0;
    }

    destroy() {
        this._stopTick();
        this._bus?.signal_unsubscribe(this._watch);
        this._bus = null;
        this._session?.abort();
        this._players.clear();
        this.menu.destroy();
        this.actor.destroy();
    }
}

// ---------------------------------------------------------------- Clocks

// Alarms (from Clocks' settings), and timers and the stopwatch (MAN's Clocks tells the
// bar about them on D-Bus while it runs; when Clocks quits, they go away).
export class ClockPills {
    constructor() {
        this.actor = new St.BoxLayout({style_class: 'man-bar-status-box', visible: false});
        this._alarm = makePill('man-bar-alarm', Gio.ThemedIcon.new('alarm-symbolic'), 'Alarm');
        this._stopwatch = makePill('man-bar-stopwatch', ownIcon('man-stopwatch'), 'Stopwatch');
        this._timerBox = new St.BoxLayout();
        this._timers = [];
        this.actor.add_child(this._alarm.actor);
        this.actor.add_child(this._timerBox);
        this.actor.add_child(this._stopwatch.actor);
        for (const p of [this._alarm, this._stopwatch])
            p.actor.connect('clicked', openClocks);

        this._interface = new Gio.Settings({schema_id: 'org.gnome.desktop.interface'});
        this._interface.connectObject('changed::clock-format', () => this._syncAlarm(), this);
        if (Gio.SettingsSchemaSource.get_default().lookup(CLOCKS_ID, true)) {
            this._clocks = new Gio.Settings({schema_id: CLOCKS_ID});
            this._clocks.connectObject('changed::alarms', () => this._syncAlarm(), this);
        }
        // An alarm comes into the next hours as time goes by.
        this._minuteId = GLib.timeout_add_seconds(GLib.PRIORITY_LOW, 30, () => {
            this._syncAlarm();
            return GLib.SOURCE_CONTINUE;
        });
        this._state = {timers: [], stopwatch: null};
        this._nameId = Gio.bus_watch_name(Gio.BusType.SESSION, CLOCKS_ID, Gio.BusNameWatcherFlags.NONE,
            () => this._connect(), () => this._disconnect());
        this._syncAlarm();
    }

    _connect() {
        Gio.DBusProxy.new_for_bus(Gio.BusType.SESSION, Gio.DBusProxyFlags.DO_NOT_AUTO_START, null,
            CLOCKS_ID, CLOCKS_PATH, CLOCKS_IFACE, null, (_o, res) => {
                try {
                    this._proxy = Gio.DBusProxy.new_finish(res);
                } catch {
                    return;
                }
                if (this._destroyed)
                    return;
                this._proxy.connect('g-properties-changed', () => this._readState());
                this._readState();
            });
    }

    _disconnect() {
        this._proxy = null;
        this._state = {timers: [], stopwatch: null};
        this._sync();
    }

    _readState() {
        try {
            const json = this._proxy?.get_cached_property('State')?.unpack();
            this._state = json ? JSON.parse(json) : {timers: [], stopwatch: null};
        } catch {
            this._state = {timers: [], stopwatch: null};
        }
        this._state.timers ??= [];
        this._sync();
    }

    _syncAlarm() {
        let next = null;
        if (this._clocks && this.enabled !== false) {
            const now = GLib.DateTime.new_now_local();
            for (const alarm of this._clocks.get_value('alarms').deep_unpack()) {
                const ring = alarm['ring_time']?.unpack?.();
                if (!ring)
                    continue;
                const time = GLib.DateTime.new_from_iso8601(ring, null)?.to_local();
                if (!time)
                    continue;
                const ahead = time.difference(now) / GLib.TIME_SPAN_HOUR;
                if (ahead > -1 && ahead <= ALARM_AHEAD_HOURS && (!next || time.compare(next) < 0))
                    next = time;
            }
        }
        if (next) {
            const h12 = this._interface.get_string('clock-format') === '12h';
            this._alarm.label.text = next.format(h12 ? '%-l:%M %p' : '%-H:%M');
        }
        this._alarm.actor.visible = !!next;
        this._syncVisible();
    }

    // Timers: one pill each (soonest first, at most three); the stopwatch: one pill.
    _sync() {
        const timers = this.enabled === false ? [] : this._state.timers.slice()
            .sort((a, b) => (a.running ? a.end : Infinity) - (b.running ? b.end : Infinity)).slice(0, 3);
        while (this._timers.length < timers.length) {
            const p = makePill('man-bar-timer', ownIcon('man-timer'), 'Timer');
            p.actor.show();
            p.actor.connect('clicked', openClocks);
            this._timerBox.add_child(p.actor);
            this._timers.push(p);
        }
        while (this._timers.length > timers.length)
            this._timers.pop().actor.destroy();
        this._timers.forEach((p, i) => {
            p.data = timers[i];
            p.actor.accessible_name = timers[i].name || 'Timer';
            if (timers[i].running)
                p.actor.remove_style_pseudo_class('paused');
            else
                p.actor.add_style_pseudo_class('paused');
        });
        const sw = this.enabled === false ? null : this._state.stopwatch;
        this._stopwatch.data = sw;
        this._stopwatch.actor.visible = !!sw;
        if (sw?.running)
            this._stopwatch.actor.remove_style_pseudo_class('paused');
        else
            this._stopwatch.actor.add_style_pseudo_class('paused');
        this._tick();
        const ticking = this._timers.some(p => p.data.running) || !!sw?.running;
        if (ticking && !this._tickId) {
            this._tickId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 250, () => {
                this._tick();
                return GLib.SOURCE_CONTINUE;
            });
        } else if (!ticking && this._tickId) {
            GLib.source_remove(this._tickId);
            this._tickId = 0;
        }
        this._syncVisible();
    }

    _tick() {
        const now = GLib.get_monotonic_time();
        for (const p of this._timers) {
            const t = p.data;
            const left = t.running ? Math.ceil((t.end - now) / 1e6) : Math.ceil(t.left ?? 0);
            const text = formatSeconds(left);
            if (p.label.text !== text)
                p.label.text = text;
        }
        const sw = this._stopwatch.data;
        if (sw) {
            const secs = sw.running ? (now - sw.start) / 1e6 : sw.elapsed ?? 0;
            const text = formatSeconds(secs);
            if (this._stopwatch.label.text !== text)
                this._stopwatch.label.text = text;
        }
    }

    _syncVisible() {
        this.actor.visible = this._alarm.actor.visible || this._timers.length > 0 || this._stopwatch.actor.visible;
    }

    refresh() {
        this._syncAlarm();
        this._sync();
    }

    destroy() {
        this._destroyed = true;
        Gio.bus_unwatch_name(this._nameId);
        GLib.source_remove(this._minuteId);
        if (this._tickId)
            GLib.source_remove(this._tickId);
        this._interface.disconnectObject(this);
        this._clocks?.disconnectObject(this);
        this._proxy = null;
        this.actor.destroy();
    }
}

// ---------------------------------------------------------------- screen recording

// Recording the screen: GNOME's own screen recorder (Ctrl+Shift+Alt+R or the screenshot
// tool) and apps recording through the screen sharing portal. A click stops it.
export class RecordPill {
    constructor() {
        const p = makePill('man-bar-record', ownIcon('man-record'), 'Stop Recording');
        Object.assign(this, p);
        this._handles = new Set();
        this.actor.connect('clicked', () => {
            if (Main.screenshotUI.screencast_in_progress)
                Main.screenshotUI.stopScreencast();
            for (const h of this._handles)
                h.stop();
        });
        Main.screenshotUI.connectObject('notify::screencast-in-progress', () => this._sync(), this);
        this._controller = global.backend.get_remote_access_controller?.() ?? null;
        this._controller?.connectObject('new-handle', (_c, handle) => {
            if (!handle.is_recording)
                return;
            this._handles.add(handle);
            handle.connect('stopped', () => {
                this._handles.delete(handle);
                this._sync();
            });
            this._sync();
        }, this);
        this._sync();
    }

    _sync() {
        const on = this.enabled !== false && (Main.screenshotUI.screencast_in_progress || this._handles.size > 0);
        if (on && !this._start) {
            this._start = GLib.get_monotonic_time();
            this._tickId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 250, () => {
                this._tick();
                return GLib.SOURCE_CONTINUE;
            });
            // The dot breathes while recording.
            if (St.Settings.get().enable_animations)
                this.icon.ease({opacity: 150, duration: 900, mode: Clutter.AnimationMode.EASE_IN_OUT_SINE,
                repeatCount: -1, autoReverse: true});
        } else if (!on && this._start) {
            this._start = 0;
            GLib.source_remove(this._tickId);
            this._tickId = 0;
            this.icon.remove_all_transitions();
            this.icon.opacity = 255;
        }
        this._tick();
        this.actor.visible = on;
    }

    _tick() {
        if (this._start)
            this.label.text = formatSeconds((GLib.get_monotonic_time() - this._start) / 1e6);
    }

    destroy() {
        Main.screenshotUI.disconnectObject(this);
        this._controller?.disconnectObject(this);
        if (this._tickId)
            GLib.source_remove(this._tickId);
        this.actor.destroy();
    }
}
