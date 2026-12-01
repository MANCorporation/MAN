// MAN Focus: Focus modes, as on a Mac. A mode silences notification pop-ups except
// from the apps chosen for it (they still collect in the notification list, quietly);
// "Do Not Disturb" is GNOME's own switch. Modes turn on by hand (Quick Settings > Focus)
// or on a schedule. Settings > Focus sets them up (com.man.focus).
//
// The names of MAN's own modes come from the man-settings catalog, so Settings and the
// desktop say the same thing in every language.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as MessageTray from 'resource:///org/gnome/shell/ui/messageTray.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import {QuickMenuToggle, SystemIndicator} from 'resource:///org/gnome/shell/ui/quickSettings.js';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const t = s => {
    const m = GLib.dgettext('man-settings', s);
    return m !== s ? m : GLib.dgettext('gnome-shell', s);
};
const BUILTIN = {
    dnd: () => t('Do Not Disturb'),
    sleep: () => t('Sleep'),
    work: () => t('Work'),
    personal: () => t('Personal'),
};

export function modeName(mode) {
    return mode.name || BUILTIN[mode.id]?.() || mode.id;
}

function minutes(hhmm) {
    const [h, m] = (hhmm || '0:0').split(':').map(Number);
    return (h || 0) * 60 + (m || 0);
}

/// Is now inside the mode's schedule? (From–to may cross midnight: then the day is
/// the one the period started on.)
function inSchedule(schedule, now) {
    if (!schedule?.on)
        return false;
    const from = minutes(schedule.from);
    const to = minutes(schedule.to);
    const cur = now.get_hour() * 60 + now.get_minute();
    const today = now.get_day_of_week() % 7; // GLib: 1 = Monday … 7 = Sunday → 0 = Sunday
    const yesterday = (today + 6) % 7;
    const days = schedule.days ?? [0, 1, 2, 3, 4, 5, 6];
    if (from === to)
        return days.includes(today);
    if (from < to)
        return days.includes(today) && cur >= from && cur < to;
    return (days.includes(today) && cur >= from) || (days.includes(yesterday) && cur < to);
}

const FocusToggle = GObject.registerClass(
class FocusToggle extends QuickMenuToggle {
    _init(focus) {
        super._init({
            title: t('Focus'),
            iconName: 'weather-clear-night-symbolic',
            toggleMode: false,
        });
        this._focus = focus;
        this.menu.setHeader('weather-clear-night-symbolic', t('Focus'));
        this._modesSection = new PopupMenu.PopupMenuSection();
        this.menu.addMenuItem(this._modesSection);
        this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        this.menu.addAction(t('Focus Settings'), () => {
            Main.overview.hide();
            Main.panel.closeQuickSettings?.();
            Gio.AppInfo.create_from_commandline('gnome-control-center man-focus', null, 0)
                .launch([], global.create_app_launch_context(0, -1));
        });
        this.connect('clicked', () => {
            // The tile: off when a mode is on, else the last used (or Do Not Disturb).
            if (focus.active)
                focus.setActive('');
            else
                focus.setActive(focus.lastUsed || 'dnd');
        });
        this.sync();
    }

    sync() {
        const focus = this._focus;
        const active = focus.modes.find(m => m.id === focus.active);
        this.checked = !!active;
        this.subtitle = active ? modeName(active) : null;
        this.iconName = active?.icon || 'weather-clear-night-symbolic';
        this._modesSection.removeAll();
        for (const mode of focus.modes) {
            const item = new PopupMenu.PopupImageMenuItem(modeName(mode), mode.icon || 'face-smile-symbolic');
            item.setOrnament(mode.id === focus.active ? PopupMenu.Ornament.CHECK : PopupMenu.Ornament.NONE);
            item.connect('activate', () => focus.setActive(mode.id === focus.active ? '' : mode.id));
            this._modesSection.addMenuItem(item);
        }
    }
});

const FocusIndicator = GObject.registerClass(
class FocusIndicator extends SystemIndicator {
    _init(focus) {
        super._init();
        this._icon = this._addIndicator();
        this.toggle = new FocusToggle(focus);
        this.quickSettingsItems.push(this.toggle);
    }

    sync(focus) {
        const active = focus.modes.find(m => m.id === focus.active);
        this._icon.icon_name = active?.icon || 'weather-clear-night-symbolic';
        this._icon.visible = !!active;
        this.toggle.sync();
    }
});

export default class ManFocus extends Extension {
    enable() {
        this._settings = this.getSettings();
        this._notifications = new Gio.Settings({schema_id: 'org.gnome.desktop.notifications'});
        this.modes = [];
        this.active = '';
        this.lastUsed = '';
        this._load();

        // Which apps may still show pop-ups: the Shell asks each app's policy.
        const self = this;
        const proto = MessageTray.NotificationApplicationPolicy.prototype;
        this._showBanners = Object.getOwnPropertyDescriptor(proto, 'showBanners');
        Object.defineProperty(proto, 'showBanners', {
            configurable: true,
            get() {
                const mode = self.modes.find(m => m.id === self.active);
                if (!mode)
                    return self._showBanners.get.call(this);
                const allowed = (mode.allowed ?? []).some(a => a === this.id || a === `${this.id}.desktop`);
                return allowed && this._settings.get_boolean('show-banners');
            },
        });

        // Quick Settings: Focus instead of GNOME's Do Not Disturb tile.
        this._indicator = new FocusIndicator(this);
        const quick = Main.panel.statusArea.quickSettings;
        this._dndItems = quick._doNotDisturb?.quickSettingsItems ?? [];
        this._dndItems.forEach(i => i.hide());
        quick.addExternalIndicator(this._indicator);
        if (quick._doNotDisturb?._indicator)
            this._dndIcon = quick._doNotDisturb._indicator;
        this._dndIcon?.hide();

        this._settings.connectObject('changed', () => this._load(), this);
        this._notifications.connectObject('changed::show-banners', () => this._dndChanged(), this);
        this._tick = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 30, () => {
            this._checkSchedules();
            return GLib.SOURCE_CONTINUE;
        });
        this._checkSchedules();
        this._apply();
    }

    disable() {
        GLib.source_remove(this._tick);
        this._settings.disconnectObject(this);
        this._notifications.disconnectObject(this);
        const proto = MessageTray.NotificationApplicationPolicy.prototype;
        if (this._showBanners)
            Object.defineProperty(proto, 'showBanners', this._showBanners);
        else
            delete proto.showBanners;
        this._dndItems.forEach(i => i.show());
        this._dndIcon?.show();
        this._indicator.quickSettingsItems.forEach(i => i.destroy());
        this._indicator.destroy();
        this._indicator = null;
        this._settings = this._notifications = null;
    }

    _load() {
        try {
            this.modes = JSON.parse(this._settings.get_string('modes'));
        } catch {
            this.modes = [];
        }
        if (!Array.isArray(this.modes))
            this.modes = [];
        const active = this._settings.get_string('active');
        if (active && active !== this.active)
            this.lastUsed = active;
        this.active = this.modes.some(m => m.id === active) ? active : '';
        this._apply();
    }

    setActive(id, scheduled = false) {
        this._settings.set_boolean('scheduled', scheduled);
        this._settings.set_string('active', id);
    }

    /// GNOME's own Do Not Disturb follows the "dnd" mode (and the other way round),
    /// so anything else that knows Do Not Disturb sees it.
    _apply() {
        if (!this._notifications)
            return;
        const dnd = this.active === 'dnd';
        if (this._notifications.get_boolean('show-banners') === dnd)
            this._notifications.set_boolean('show-banners', !dnd);
        this._indicator?.sync(this);
    }

    _dndChanged() {
        const off = !this._notifications.get_boolean('show-banners');
        if (off && this.active !== 'dnd')
            this.setActive('dnd');
        else if (!off && this.active === 'dnd')
            this.setActive('');
    }

    _checkSchedules() {
        const now = GLib.DateTime.new_now_local();
        const due = this.modes.find(m => inSchedule(m.schedule, now));
        const scheduled = this._settings.get_boolean('scheduled');
        if (due && !this.active && this._lastDue !== due.id)
            this.setActive(due.id, true);
        else if (!due && scheduled && this.active)
            this.setActive('');
        // A mode the user turned off during its scheduled time stays off until the next one.
        this._lastDue = due?.id ?? null;
    }
}
