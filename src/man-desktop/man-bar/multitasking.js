// MAN multitasking: the Super key (one press: the launcher, two quick presses: the
// overview), Super+1…9 to go to Desktop 1…9 and Super+Shift+1…9 to move the window there
// (GNOME's own switch, with its slide; a desktop that does not exist yet means the last
// one), a smoother slide, the desktop's name in the switch pop-up, and the desktops in
// the bar (dots: click one to go there, scroll to move along).
import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as WorkspaceAnimation from 'resource:///org/gnome/shell/ui/workspaceAnimation.js';
import * as WorkspaceSwitcherPopup from 'resource:///org/gnome/shell/ui/workspaceSwitcherPopup.js';

const DOUBLE_PRESS_MS = 350;
const SLIDES = {
    smooth: {duration: 420, mode: Clutter.AnimationMode.EASE_OUT_QUINT},
    quick: {duration: 250, mode: Clutter.AnimationMode.EASE_OUT_CUBIC},
};

function t(s) {
    const m = GLib.dgettext('man-settings', s);
    return m !== s ? m : GLib.dgettext('gnome-shell', s);
}

export function desktopName(index) {
    return t('Desktop %d').replace('%d', String(index + 1));
}

// The desktops in the bar: one dot each, the current one a wider pill.
export const DesktopsIndicator = GObject.registerClass(
class DesktopsIndicator extends St.Button {
    _init() {
        this._box = new St.BoxLayout({style_class: 'man-bar-desktops-box', y_align: Clutter.ActorAlign.CENTER});
        super._init({style_class: 'man-bar-pill man-bar-desktops', child: this._box,
            can_focus: true, reactive: true, y_align: Clutter.ActorAlign.CENTER});
        const manager = global.workspace_manager;
        manager.connectObject('notify::n-workspaces', () => this._sync(),
            'active-workspace-changed', () => this._sync(), this);
        this.connect('scroll-event', (actor, event) => {
            const dir = event.get_scroll_direction();
            const step = dir === Clutter.ScrollDirection.UP || dir === Clutter.ScrollDirection.LEFT ? -1
                : dir === Clutter.ScrollDirection.DOWN || dir === Clutter.ScrollDirection.RIGHT ? 1 : 0;
            if (step)
                this._go(manager.get_active_workspace_index() + step);
            return Clutter.EVENT_STOP;
        });
        this.connect('destroy', () => manager.disconnectObject(this));
        this._sync();
    }

    _go(index) {
        const manager = global.workspace_manager;
        if (index < 0 || index >= manager.n_workspaces)
            return;
        manager.get_workspace_by_index(index).activate(global.get_current_time());
    }

    _sync() {
        const manager = global.workspace_manager;
        const active = manager.get_active_workspace_index();
        this._box.destroy_all_children();
        for (let i = 0; i < manager.n_workspaces; i++) {
            const dot = new St.Button({style_class: 'man-bar-desktop-dot', can_focus: false,
                y_align: Clutter.ActorAlign.CENTER, accessible_name: desktopName(i)});
            if (i === active)
                dot.add_style_pseudo_class('active');
            dot.connect('clicked', () => this._go(i));
            this._box.add_child(dot);
        }
        this.accessible_name = desktopName(active);
    }
});

export class Multitasking {
    constructor(settings, launcher) {
        this._settings = settings;
        this._launcher = launcher;
    }

    enable(injections) {
        // The Super key: GNOME's own handler (the overview) is paused while MAN's runs.
        GObject.signal_handlers_block_matched(global.display, {signalId: 'overlay-key'});
        this._overlayId = global.display.connect('overlay-key', () => this._onSuper());
        // The Super key also works while the launcher or a menu is open.
        Main.wm.allowKeybinding('overlay-key',
            Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW | Shell.ActionMode.POPUP);
        this._lastSuper = 0;

        // Super+N and Super+Shift+N (also from the launcher).
        const modes = Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW | Shell.ActionMode.POPUP;
        for (let n = 1; n <= 9; n++) {
            for (const action of ['switch', 'move']) {
                Main.wm.setCustomKeybindingHandler(`${action}-to-workspace-${n}`, modes,
                    (display, window, event, binding) => this._goTo(action, n, display, window, event, binding));
            }
        }

        // A smoother slide between desktops: GNOME's own, longer and softer.
        const settings = this._settings;
        injections.overrideMethod(WorkspaceAnimation.WorkspaceAnimationController.prototype, 'animateSwitch',
            original => function (...args) {
                original.apply(this, args);
                const slide = SLIDES[settings.get_string('desktop-animation')] ?? SLIDES.smooth;
                for (const group of this._switchData?.monitors ?? []) {
                    const transition = group.get_transition('progress');
                    if (!transition)
                        continue;
                    transition.set_duration(slide.duration);
                    transition.set_progress_mode(slide.mode);
                }
            });

        // The switch pop-up: the desktop's name above GNOME's dots.
        injections.overrideMethod(WorkspaceSwitcherPopup.MonitorWorkspaceSwitcherPopup.prototype, 'redisplay',
            original => function (activeIndex) {
                original.call(this, activeIndex);
                this._list.add_style_class_name('man-desktop-osd');
                this._list.orientation = Clutter.Orientation.VERTICAL;
                const dots = new St.BoxLayout({style_class: 'man-desktop-osd-dots', x_align: Clutter.ActorAlign.CENTER});
                for (const child of this._list.get_children()) {
                    this._list.remove_child(child);
                    dots.add_child(child);
                }
                this._list.add_child(new St.Label({text: desktopName(activeIndex), style_class: 'man-desktop-osd-name',
                    x_align: Clutter.ActorAlign.CENTER}));
                this._list.add_child(dots);
            });
    }

    // One press: the single-press action at once. A second press soon after: the
    // double-press action instead (the launcher that the first press opened closes).
    _onSuper() {
        const now = GLib.get_monotonic_time() / 1000;
        const isDouble = now - this._lastSuper < DOUBLE_PRESS_MS;
        this._lastSuper = isDouble ? 0 : now;
        const single = this._settings.get_string('super-action');
        const double = this._settings.get_string('super-double-action');
        if (!isDouble) {
            // In the overview, one press goes back to the desktop.
            if (Main.overview.visible && !this._launcher.isOpen) {
                Main.overview.hide();
                return;
            }
            this._run(single);
            return;
        }
        if (double === 'none' || double === single) {
            this._run(single);
            return;
        }
        // Undo the first press, then do the double-press action.
        if (single === 'launcher')
            this._launcher.close(true);
        else if (single === 'overview')
            Main.overview.hide();
        this._run(double);
    }

    _run(action) {
        if (action === 'launcher') {
            if (Main.overview.visible)
                Main.overview.hide();
            this._launcher.toggle();
        } else if (action === 'overview') {
            this._launcher.close(true);
            Main.overview.toggle();
        }
    }

    // GNOME's own switch (slide and pop-up); a desktop past the last one means the last.
    _goTo(action, n, display, window, event, binding) {
        const manager = global.workspace_manager;
        const index = Math.min(n, manager.n_workspaces);
        this._launcher.close(true);
        Main.wm._showWorkspaceSwitcher(display, window, event,
            {get_name: () => `${action}-to-workspace-${index}`, get_mask: () => binding.get_mask()});
    }

    disable() {
        Main.wm.allowKeybinding('overlay-key', Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW);
        if (this._overlayId) {
            global.display.disconnect(this._overlayId);
            this._overlayId = 0;
        }
        GObject.signal_handlers_unblock_matched(global.display, {signalId: 'overlay-key'});
        const modes = Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW;
        for (let n = 1; n <= 9; n++) {
            for (const action of ['switch', 'move']) {
                Main.wm.setCustomKeybindingHandler(`${action}-to-workspace-${n}`, modes,
                    Main.wm._showWorkspaceSwitcher.bind(Main.wm));
            }
        }
    }
}
