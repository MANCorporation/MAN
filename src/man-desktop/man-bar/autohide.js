// MAN Bar hiding by itself (Settings > MAN Bar > Hide Automatically).
//   never       — always there; windows keep clear of it.
//   intellihide — slides away while a window touches it, comes back when there is room.
//   always      — slides away; the pointer at that edge of the screen brings it back.
// While hiding is on, windows may use the whole screen (the bar takes no room). A thin
// strip along the screen edge brings the bar back; it stays while the pointer is on it,
// a menu of the bar is open or the launcher is open.
import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const SLIDE_MS = 250;
const LEAVE_DELAY_MS = 600;
const EDGE_SIZE = 2;

export class AutoHide {
    constructor(isLauncherOpen) {
        this._isLauncherOpen = isLauncherOpen;
        this._mode = 'never';
        this._top = false;
        this._hidden = false;
        this._revealed = false;
    }

    // Applied whenever the bar's settings change.
    set(mode, top) {
        const changed = mode !== this._mode || top !== this._top;
        this._top = top;
        if (mode !== this._mode) {
            this._teardown();
            this._mode = mode;
            this._setStruts(mode === 'never');
            if (mode !== 'never')
                this._setup();
        }
        if (changed && this._hidden) {
            // The bar moved to the other edge while hidden: hide it there instead.
            Main.layoutManager.panelBox.translation_y = this._offset();
        }
        this._placeEdge();
        this._queueUpdate();
    }

    _offset() {
        const box = Main.layoutManager.panelBox;
        return this._top ? -box.height : box.height;
    }

    // Whether windows keep clear of the bar (GNOME's "struts" for the bar's box).
    _setStruts(on) {
        const layout = Main.layoutManager;
        const i = layout._findActor(layout.panelBox);
        if (i < 0 || layout._trackedActors[i].affectsStruts === on)
            return;
        layout._trackedActors[i].affectsStruts = on;
        layout._queueUpdateRegions();
    }

    _setup() {
        const box = Main.layoutManager.panelBox;
        this._boxReactive = box.reactive;
        this._boxTrackHover = box.track_hover;
        box.reactive = true;
        box.track_hover = true;
        box.connectObject('notify::hover', () => this._onHover(), this);

        this._edge = new St.Widget({name: 'man-bar-edge', reactive: true, track_hover: true});
        this._edge.connect('notify::hover', () => this._onHover());
        Main.layoutManager.addTopChrome(this._edge);
        this._edge.connect('enter-event', () => {
            this._revealed = true;
            this._update();
            return Clutter.EVENT_PROPAGATE;
        });

        const queue = () => this._queueUpdate();
        global.display.connectObject('restacked', queue, 'window-created', (d, w) => this._watch(w),
            'notify::focus-window', queue, this);
        global.workspace_manager.connectObject('active-workspace-changed', queue, this);
        Main.overview.connectObject('showing', queue, 'hidden', queue, this);
        Main.layoutManager.connectObject('monitors-changed', () => {
            this._placeEdge();
            queue();
        }, this);
        for (const actor of global.get_window_actors())
            this._watch(actor.meta_window);
        this._placeEdge();
    }

    _watch(window) {
        if (!window || this._mode === 'never')
            return;
        const queue = () => this._queueUpdate();
        window.connectObject('position-changed', queue, 'size-changed', queue,
            'notify::minimized', queue, 'unmanaged', () => {
                window.disconnectObject(this);
                queue();
            }, this);
    }

    _teardown() {
        const box = Main.layoutManager.panelBox;
        if (this._edge) {
            box.disconnectObject(this);
            box.reactive = this._boxReactive;
            box.track_hover = this._boxTrackHover;
            this._edge.destroy();
            this._edge = null;
        }
        global.display.disconnectObject(this);
        global.workspace_manager.disconnectObject(this);
        Main.overview.disconnectObject(this);
        Main.layoutManager.disconnectObject(this);
        for (const actor of global.get_window_actors())
            actor.meta_window?.disconnectObject(this);
        this._clearTimers();
        this._revealed = false;
        this._show();
    }

    _clearTimers() {
        if (this._updateId) {
            GLib.source_remove(this._updateId);
            this._updateId = 0;
        }
        if (this._leaveId) {
            GLib.source_remove(this._leaveId);
            this._leaveId = 0;
        }
    }

    _placeEdge() {
        const monitor = Main.layoutManager.primaryMonitor;
        if (!this._edge || !monitor)
            return;
        this._edge.set_size(monitor.width, EDGE_SIZE);
        this._edge.set_position(monitor.x, this._top ? monitor.y : monitor.y + monitor.height - EDGE_SIZE);
    }

    _hovered() {
        return Main.layoutManager.panelBox.hover || !!this._edge?.hover;
    }

    _onHover() {
        if (this._hovered()) {
            if (this._leaveId) {
                GLib.source_remove(this._leaveId);
                this._leaveId = 0;
            }
            return;
        }
        // The pointer left the bar: it may hide again a moment later.
        this._leaveId ||= GLib.timeout_add(GLib.PRIORITY_DEFAULT, LEAVE_DELAY_MS, () => {
            this._leaveId = 0;
            if (!this._hovered())
                this._revealed = false;
            this._update();
            return GLib.SOURCE_REMOVE;
        });
    }

    _queueUpdate() {
        this._updateId ||= GLib.timeout_add(GLib.PRIORITY_DEFAULT, 80, () => {
            this._updateId = 0;
            this._update();
            return GLib.SOURCE_REMOVE;
        });
    }

    // Does a window on this desktop touch the place where the bar is?
    _touched() {
        const box = Main.layoutManager.panelBox;
        const bar = {x: box.x, y: box.y, width: box.width, height: box.height};
        const workspace = global.workspace_manager.get_active_workspace();
        const monitor = Main.layoutManager.primaryIndex;
        for (const actor of global.get_window_actors()) {
            const w = actor.meta_window;
            if (!w || w.minimized || !w.showing_on_its_workspace() || w.get_monitor() !== monitor)
                continue;
            if (!w.located_on_workspace(workspace) || w.skip_taskbar)
                continue;
            const type = w.get_window_type();
            if (type === Meta.WindowType.DESKTOP || type === Meta.WindowType.DOCK)
                continue;
            const r = w.get_frame_rect();
            if (r.x < bar.x + bar.width && r.x + r.width > bar.x &&
                r.y < bar.y + bar.height && r.y + r.height > bar.y)
                return true;
        }
        return false;
    }

    _update() {
        if (this._mode === 'never') {
            this._show();
            return;
        }
        const busy = this._revealed || this._hovered() ||
            !!Main.panel.menuManager.activeMenu || this._isLauncherOpen();
        let hide;
        if (busy)
            hide = false;
        else if (Main.overview.visible)
            hide = true;
        else if (this._mode === 'always')
            hide = true;
        else
            hide = this._touched();
        if (hide)
            this._hide();
        else
            this._show();
        // A menu of the bar was open: look again once it may have closed.
        if (Main.panel.menuManager.activeMenu)
            this._queueUpdate();
    }

    _hide() {
        if (this._hidden)
            return;
        this._hidden = true;
        Main.layoutManager.panelBox.ease({translation_y: this._offset(), duration: SLIDE_MS,
            mode: Clutter.AnimationMode.EASE_OUT_CUBIC});
    }

    _show() {
        if (!this._hidden)
            return;
        this._hidden = false;
        Main.layoutManager.panelBox.ease({translation_y: 0, duration: SLIDE_MS,
            mode: Clutter.AnimationMode.EASE_OUT_CUBIC});
    }

    destroy() {
        this._teardown();
        this._setStruts(true);
        Main.layoutManager.panelBox.remove_all_transitions();
        Main.layoutManager.panelBox.translation_y = 0;
    }
}
