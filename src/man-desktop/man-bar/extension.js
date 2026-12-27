// MAN Bar: one floating bar at the bottom of the screen instead of the top bar and the
// dock. Left: the MAN button (opens the app launchpad), then the apps (the Shell's own
// dash: favourites and open apps), plugged-in drives and the Trash. Right: pills for what is playing, alarms, timers,
// the stopwatch, screen recording, Focus,
// the system menu (network, sound, battery) and the date and time.
//
// It is the Shell's own top bar, moved and restyled: every menu, indicator and
// keyboard shortcut keeps working. The Activities view's own dash is hidden (the bar
// has the apps); the view itself is unchanged.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Mtk from 'gi://Mtk';
import St from 'gi://St';

import * as Dash from 'resource:///org/gnome/shell/ui/dash.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as Panel from 'resource:///org/gnome/shell/ui/panel.js';
import {ControlsState} from 'resource:///org/gnome/shell/ui/overviewControls.js';
import {Extension, InjectionManager} from 'resource:///org/gnome/shell/extensions/extension.js';

import {Launcher} from './launcher.js';
import {DesktopsIndicator, Multitasking} from './multitasking.js';
import {AutoHide} from './autohide.js';
import {Places} from './places.js';
import {SatchelPills} from './satchels.js';
import {ClockPills, MediaPill, RecordPill, hideDuplicatePlayers, setIconDir} from './pills.js';

let iconSize = 32;
// GNOME's accent colours (Settings > Appearance), for the "accent" glass.
const ACCENTS = {
    blue: [53, 132, 228], teal: [33, 144, 164], green: [58, 148, 74], yellow: [200, 136, 0],
    orange: [237, 91, 0], red: [230, 45, 66], pink: [213, 97, 153], purple: [145, 65, 172], slate: [111, 131, 150],
};

// The apps in the bar: the Shell's dash at a fixed size, without its "show apps"
// button (the MAN button opens the launchpad).
const BarDash = GObject.registerClass(
class BarDash extends Dash.Dash {
    _init() {
        super._init();
        Main.ctrlAltTabManager.removeGroup(this);
        this.add_style_class_name('man-bar-apps');
        this._showAppsIcon.hide();
    }

    _adjustIconSize() {
        if (this.iconSize === iconSize)
            return;
        this.iconSize = iconSize;
        this.emit('icon-size-changed');
        for (const actor of this._box.get_children())
            actor.child?._delegate?.icon?.setIconSize(iconSize);
        this._showAppsIcon.icon.setIconSize(iconSize);
    }
});

// What is playing (any MPRIS player): cover and title; a click plays or pauses.
// The Focus mode that is on (MAN Focus; or GNOME's Do Not Disturb without it): its icon
// and name, red for Do Not Disturb. A click turns it off.
const t = s => {
    const m = GLib.dgettext('man-settings', s);
    return m !== s ? m : GLib.dgettext('gnome-shell', s);
};
const FOCUS_NAMES = {dnd: 'Do Not Disturb', sleep: 'Sleep', work: 'Work', personal: 'Personal'};

class DndPill {
    constructor() {
        this._settings = new Gio.Settings({schema_id: 'org.gnome.desktop.notifications'});
        const source = Gio.SettingsSchemaSource.get_default();
        if (source.lookup('com.man.focus', true))
            this._focus = new Gio.Settings({schema_id: 'com.man.focus'});
        this.actor = new St.Button({style_class: 'man-bar-pill man-bar-dnd', can_focus: true});
        const box = new St.BoxLayout({style_class: 'man-bar-pill-box'});
        this._icon = new St.Icon({icon_name: 'notifications-disabled-symbolic', style_class: 'man-bar-pill-icon'});
        box.add_child(this._icon);
        this._label = new St.Label({y_align: Clutter.ActorAlign.CENTER});
        box.add_child(this._label);
        this.actor.set_child(box);
        this.actor.connect('clicked', () => {
            if (this._focus)
                this._focus.set_string('active', '');
            this._settings.set_boolean('show-banners', true);
        });
        this._settings.connectObject('changed::show-banners', () => this._sync(), this);
        this._focus?.connectObject('changed', () => this._sync(), this);
        this._sync();
    }

    _sync() {
        let id = this._settings.get_boolean('show-banners') ? '' : 'dnd';
        let mode = null;
        if (this._focus) {
            id = this._focus.get_string('active') || id;
            try {
                mode = JSON.parse(this._focus.get_string('modes')).find(m => m.id === id) ?? null;
            } catch {
            }
        }
        this.actor.visible = !!id && this.enabled !== false;
        if (!id)
            return;
        this._label.text = mode?.name || t(FOCUS_NAMES[id] ?? id);
        this._icon.icon_name = mode?.icon || 'notifications-disabled-symbolic';
        if (id === 'dnd')
            this.actor.remove_style_class_name('man-bar-focus');
        else
            this.actor.add_style_class_name('man-bar-focus');
    }

    destroy() {
        this._settings.disconnectObject(this);
        this._focus?.disconnectObject(this);
        this.actor.destroy();
    }
}

export default class ManBar extends Extension {
    enable() {
        const layout = Main.layoutManager;
        const panel = Main.panel;
        this._injections = new InjectionManager();

        // The top bar's box goes to the bottom edge of the main screen; the bar floats
        // inside it (stylesheet: the box's padding), so windows still stop above it.
        this._injections.overrideMethod(layout, '_updateBoxes', original => {
            const self = this;
            return function (...args) {
                original.apply(this, args);
                self._place();
            };
        });
        layout.panelBox.add_style_class_name('man-bar-box');
        panel.add_style_class_name('man-bar');
        layout.panelBox.connectObject('notify::height', () => this._place(), this);
        // GNOME gives each side of the bar at most half of it, for the clock in the middle.
        // Here the middle is mostly empty: the apps may use all the room up to the right side.
        this._injections.overrideMethod(Panel.Panel.prototype, 'vfunc_allocate', original =>
            function (box) {
                if (this !== panel || this._centerBox.get_preferred_width(-1)[1] > 0) {
                    original.call(this, box);
                    return;
                }
                this.set_allocation(box);
                const width = box.x2 - box.x1;
                const right = Math.min(this._rightBox.get_preferred_width(-1)[1], width);
                const left = Math.min(this._leftBox.get_preferred_width(-1)[1], width - right);
                const rtl = this.get_text_direction() === Clutter.TextDirection.RTL;
                const child = new Clutter.ActorBox({y1: 0, y2: box.y2 - box.y1});
                const place = (actor, x, w) => {
                    child.x1 = rtl ? width - x - w : x;
                    child.x2 = child.x1 + w;
                    actor.allocate(child);
                };
                place(this._leftBox, 0, left);
                place(this._centerBox, left, 0);
                place(this._rightBox, width - right, right);
            });

        // Left: the MAN button and the apps.
        this._activities = panel.statusArea.activities?.container ?? null;
        this._activities?.hide();
        this._logo = new St.Button({
            style_class: 'panel-button man-bar-logo',
            can_focus: true,
            accessible_name: 'MAN',
            child: new St.Icon({
                gicon: Gio.FileIcon.new(this.dir.get_child('man-logo.svg')),
                icon_size: 22,
            }),
        });
        this._logo.connect('clicked', () => this._toggleLaunchpad());
        panel._leftBox.insert_child_at_index(this._logo, 0);
        this._launcher = new Launcher();
        this._launcher.onToggled = open => {
            if (open)
                this._logo.add_style_pseudo_class('checked');
            else
                this._logo.remove_style_pseudo_class('checked');
        };
        // GNOME's overview (all windows and workspaces), next to the MAN button.
        this._overviewButton = new St.Button({
            style_class: 'panel-button man-bar-overview',
            can_focus: true,
            accessible_name: GLib.dgettext('gnome-shell', 'Activities'),
            child: new St.Icon({icon_name: 'focus-windows-symbolic', icon_size: 18}),
        });
        this._overviewButton.connect('clicked', () => {
            this._launcher.close();
            Main.overview.toggle();
        });
        panel._leftBox.insert_child_at_index(this._overviewButton, 1);
        this._desktops = new DesktopsIndicator();
        panel._leftBox.insert_child_at_index(this._desktops, 2);
        this._separator = new St.Widget({style_class: 'man-bar-separator', y_align: Clutter.ActorAlign.CENTER});
        panel._leftBox.insert_child_at_index(this._separator, 3);
        this._dash = new BarDash();
        this._dash.y_align = Clutter.ActorAlign.CENTER;
        panel._leftBox.insert_child_at_index(this._dash, 4);
        this._places = new Places();
        panel._leftBox.insert_child_at_index(this._places.actor, 5);
        // Windows minimize into their app's icon in the bar (and come back out of it):
        // the Shell animates towards each window's icon geometry.
        this._dash._box.connectObject('notify::allocation', () => this._queueIconGeometry(), this);
        global.display.connectObject('window-created', () => this._queueIconGeometry(), this);
        global.window_manager.connectObject('minimize', () => this._updateIconGeometry(), this);

        // Right: pills, then the system menu, then the date and time.
        this._dateMenu = panel.statusArea.dateMenu?.container ?? null;
        if (this._dateMenu) {
            this._dateParent = this._dateMenu.get_parent();
            this._dateParent.remove_child(this._dateMenu);
            panel._rightBox.add_child(this._dateMenu);
        }
        setIconDir(this.dir.get_child('icons').get_path());
        this._media = new MediaPill();
        this._showDuplicates = hideDuplicatePlayers();
        this._clocks = new ClockPills();
        this._record = new RecordPill();
        this._dnd = new DndPill();
        this._satchels = new SatchelPills();
        // GNOME's own recording indicator: the red recording pill takes its place.
        this._stockRecord = panel.statusArea.screenRecording?.container ?? null;
        if (this._stockRecord) {
            this._stockRecordParent = this._stockRecord.get_parent();
            this._stockRecordIndex = this._stockRecordParent?.get_children().indexOf(this._stockRecord) ?? -1;
            this._stockRecordParent?.remove_child(this._stockRecord);
        }
        const quick = panel.statusArea.quickSettings?.container;
        const at = Math.max(0, quick ? panel._rightBox.get_children().indexOf(quick) : 0);
        // Order: what is playing, Satchels, alarm/timers/stopwatch, recording, Focus.
        for (const actor of [this._dnd.actor, this._record.actor, this._clocks.actor, this._satchels.actor, this._media.actor])
            panel._rightBox.insert_child_at_index(actor, at);

        // The Activities view's own dash: hidden and given no room (the bar has the apps).
        const overviewDash = Main.overview._overview?._controls?.dash;
        if (overviewDash) {
            this._overviewDash = overviewDash;
            overviewDash.hide();
            overviewDash.get_preferred_height = () => [0, 0];
        }

        this._launchpadLayout();

        // The bar, menus, Quick Settings and pop-ups always in their dark (navy glass)
        // style, also when apps use the light style.
        this._colorScheme = Main.sessionMode.colorScheme;
        Main.sessionMode.colorScheme = 'force-dark';
        St.Settings.get().notify('color-scheme');

        // Settings > MAN Bar: applied now and whenever something changes.
        this._settings = new Gio.Settings({schema_id: 'com.man.desktop.bar'});
        this._settings.connectObject('changed', () => this._apply(), this);
        this._interface = new Gio.Settings({schema_id: 'org.gnome.desktop.interface'});
        this._interface.connectObject('changed::accent-color', () => this._apply(), this);
        const blurSchema = Gio.SettingsSchemaSource.get_default().lookup('com.man.desktop.blur.panel', true);
        this._blurPanel = blurSchema ? new Gio.Settings({schema_id: 'com.man.desktop.blur.panel'}) : null;
        // Glass turned on or off (MAN Glass marks the desktop): the bar follows.
        Main.uiGroup.connectObject('notify::style-class', () => this._apply(), this);
        this._autoHide = new AutoHide(() => this._launcher?.isOpen ?? false);
        // Tooltips of the apps open below the bar when it is at the top.
        const self = this;
        this._injections.overrideMethod(Dash.DashItemContainer.prototype, 'showLabel', original =>
            function (...args) {
                original.apply(this, args);
                if (!self._top || !Main.panel.contains(this) || !this.label.visible)
                    return;
                const [, stageY] = this.get_transformed_position();
                const yOffset = this.label.get_theme_node().get_length('-y-offset');
                this.label.y = stageY + this.allocation.get_height() + yOffset;
            });
        this._multitasking = new Multitasking(this._settings, this._launcher);
        this._multitasking.enable(this._injections);
        this._apply();

        this._place();
        layout._updateBoxes();
        Main.overview.connectObject('showing', () => this._overviewButton.add_style_pseudo_class('checked'),
            'hidden', () => this._overviewButton.remove_style_pseudo_class('checked'), this);
    }

    // Settings > MAN Bar.
    _apply() {
        const st = this._settings;
        const panel = Main.panel;
        const layout = Main.layoutManager;
        const edge = st.get_string('style') === 'edge';
        const top = st.get_string('position') === 'top';
        this._top = top;
        const radius = edge ? 0 : st.get_int('corner-radius');
        const height = st.get_int('height');

        // The glass: its colour and strength (the launcher's glass follows).
        const tint = st.get_string('tint');
        // With glass off nothing is blurred behind the bar, so it stays nearly solid.
        const glass = Main.uiGroup.has_style_class_name('man-glass');
        let alpha = tint === 'clear' ? 0 : st.get_int('tint-strength') / 100;
        if (!glass)
            alpha = Math.max(alpha, 0.94);
        const [r, g, b] = tint === 'black' ? [0, 0, 0] : tint === 'graphite' ? [38, 38, 44]
            : tint === 'accent' ? ACCENTS[this._interface.get_string('accent-color')] ?? ACCENTS.blue
                : [14, 22, 40];
        const color = `rgba(${r}, ${g}, ${b}, ${alpha.toFixed(2)})`;
        panel.set_style(`height: ${height}px; border-radius: ${radius}px; background-color: ${color} !important;` +
            (edge ? (top ? ' border-width: 0 0 1px 0;' : ' border-width: 1px 0 0 0;') : ''));
        layout.panelBox.set_style(edge ? 'padding: 0;' : top ? 'padding: 8px 10px 0 10px;' : null);
        // Notifications come in below a bar at the top (unless it hides by itself).
        const autohide = st.get_string('autohide');
        Main.messageTray._bannerBin.set_style(top && autohide === 'never'
            ? `margin-top: ${height + (edge ? 0 : 8)}px;` : null);
        if (this._blurPanel && this._blurPanel.get_int('corner-radius') !== radius)
            this._blurPanel.set_int('corner-radius', radius);
        this._launcher.setTint(tint === 'navy' && (alpha === 0.46 || !glass) ? null
            : `rgba(${r}, ${g}, ${b}, ${Math.min(1, alpha + 0.04).toFixed(2)})`);

        // App icons: size, a dot under open apps, left or in the middle.
        const size = st.get_int('icon-size');
        if (size !== iconSize) {
            iconSize = size;
            this._dash._adjustIconSize();
            this._dash._queueRedisplay?.();
        }
        if (st.get_boolean('show-running'))
            this._dash.remove_style_class_name('man-bar-no-running');
        else
            this._dash.add_style_class_name('man-bar-no-running');
        const center = st.get_string('apps-position') === 'center';
        const box = center ? panel._centerBox : panel._leftBox;
        if (this._dash.get_parent() !== box) {
            this._dash.get_parent()?.remove_child(this._dash);
            if (center)
                box.add_child(this._dash);
            else
                box.insert_child_above(this._dash, this._separator);
            this._places.actor.get_parent()?.remove_child(this._places.actor);
            box.insert_child_above(this._places.actor, this._dash);
        }
        this._places.set(st.get_boolean('show-drives'), st.get_boolean('show-trash'), iconSize);

        // What the bar shows.
        this._logo.visible = st.get_boolean('show-man-button');
        this._overviewButton.visible = st.get_boolean('show-overview-button');
        this._desktops.visible = st.get_boolean('show-desktops');
        this._separator.visible = !center && (this._logo.visible || this._overviewButton.visible || this._desktops.visible);
        this._media.enabled = st.get_boolean('show-media');
        this._media._update();
        this._clocks.enabled = st.get_boolean('show-clocks');
        this._clocks.refresh();
        this._record.enabled = st.get_boolean('show-recording');
        this._record._sync();
        this._dnd.enabled = st.get_boolean('show-focus');
        this._dnd._sync();
        this._place();
        this._autoHide.set(autohide, top);
        this._queueIconGeometry();
    }

    // The Activities view with the bar at the bottom: nothing goes behind the bar, and
    // the app grid is a launchpad (search and apps, without the small workspace strip).
    _launchpadLayout() {
        const layoutManager = Main.overview._overview?._controls?.layout_manager;
        if (!layoutManager)
            return;
        const proto = Object.getPrototypeOf(layoutManager);
        this._injections.overrideMethod(proto, '_computeWorkspacesBoxForState', original =>
            function (state, box, searchHeight, dashHeight, thumbnailsHeight, spacing) {
                const inset = Math.max(0, box.y2 - this._workAreaBox.y2);
                const result = original.call(this, state, box, searchHeight, dashHeight + inset,
                    thumbnailsHeight, spacing);
                if (state === ControlsState.APP_GRID)
                    result.set_size(result.get_width(), 0);
                return result;
            });
        this._injections.overrideMethod(proto, '_getAppDisplayBoxForState', original =>
            function (state, box, searchHeight, dashHeight, workspacesBox, spacing) {
                const inset = Math.max(0, box.y2 - this._workAreaBox.y2);
                return original.call(this, state, box, searchHeight, dashHeight + inset, workspacesBox, spacing);
            });
        layoutManager.layout_changed();
    }

    _place() {
        const layout = Main.layoutManager;
        const monitor = layout.primaryMonitor;
        if (!monitor)
            return;
        layout.panelBox.set_position(monitor.x,
            this._top ? monitor.y : monitor.y + monitor.height - layout.panelBox.height);
        this._dash?.setMaxSize(Math.round(monitor.width * 0.55), iconSize + 8);
    }

    _queueIconGeometry() {
        this._geometryId ||= GLib.idle_add(GLib.PRIORITY_LOW, () => {
            this._geometryId = 0;
            this._updateIconGeometry();
            return GLib.SOURCE_REMOVE;
        });
    }

    _updateIconGeometry() {
        if (!this._dash)
            return;
        for (const container of this._dash._box.get_children()) {
            const icon = container.child;
            const app = icon?.app;
            if (!app || !icon.mapped)
                continue;
            const [x, y] = icon.get_transformed_position();
            const [width, height] = icon.get_transformed_size();
            const rect = new Mtk.Rectangle({x: Math.round(x), y: Math.round(y),
                width: Math.round(width), height: Math.round(height)});
            for (const window of app.get_windows())
                window.set_icon_geometry(rect);
        }
    }

    _toggleLaunchpad() {
        this._launcher.toggle();
    }

    disable() {
        const layout = Main.layoutManager;
        const panel = Main.panel;
        Main.overview.disconnectObject(this);
        this._autoHide.destroy();
        this._autoHide = null;
        Main.messageTray._bannerBin.set_style(null);
        this._top = false;
        this._showDuplicates?.();
        this._showDuplicates = null;
        this._multitasking.disable();
        this._multitasking = null;
        this._settings.disconnectObject(this);
        this._interface.disconnectObject(this);
        Main.uiGroup.disconnectObject(this);
        this._settings = this._interface = null;
        this._blurPanel?.reset('corner-radius');
        this._blurPanel = null;
        panel.set_style(null);
        layout.panelBox.set_style(null);
        layout.panelBox.disconnectObject(this);
        global.display.disconnectObject(this);
        global.window_manager.disconnectObject(this);
        if (this._geometryId) {
            GLib.source_remove(this._geometryId);
            this._geometryId = 0;
        }
        Main.sessionMode.colorScheme = this._colorScheme;
        St.Settings.get().notify('color-scheme');
        this._injections.clear();
        this._injections = null;
        Main.overview._overview?._controls?.layout_manager?.layout_changed();

        if (this._overviewDash) {
            delete this._overviewDash.get_preferred_height;
            this._overviewDash.show();
            this._overviewDash = null;
        }
        this._media.destroy();
        this._clocks.destroy();
        this._record.destroy();
        this._dnd.destroy();
        this._satchels.destroy();
        this._satchels = null;
        this._media = this._clocks = this._record = this._dnd = null;
        if (this._stockRecord && this._stockRecordParent) {
            this._stockRecordParent.insert_child_at_index(this._stockRecord, Math.max(0, this._stockRecordIndex));
            this._stockRecord = this._stockRecordParent = null;
        }
        if (this._dateMenu) {
            panel._rightBox.remove_child(this._dateMenu);
            this._dateParent.add_child(this._dateMenu);
            this._dateMenu = this._dateParent = null;
        }
        this._places.destroy();
        this._places = null;
        this._dash.destroy();
        this._desktops.destroy();
        this._desktops = null;
        this._separator.destroy();
        this._launcher.destroy();
        this._overviewButton.destroy();
        this._logo.destroy();
        this._dash = this._separator = this._logo = this._launcher = this._overviewButton = null;
        this._activities?.show();
        this._activities = null;
        panel.remove_style_class_name('man-bar');
        layout.panelBox.remove_style_class_name('man-bar-box');
        layout._updateBoxes();
    }
}
