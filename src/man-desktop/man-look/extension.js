// MAN's look for system dialogs: stylesheet.css, and the dialog's action button
// (the last one, as in macOS alerts) marked so that it can be blue. Also: Resources in
// the System folder, and the live session starting on the desktop.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import Clutter from 'gi://Clutter';

import * as Dialog from 'resource:///org/gnome/shell/ui/dialog.js';
import * as MessageTray from 'resource:///org/gnome/shell/ui/messageTray.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {Extension, InjectionManager} from 'resource:///org/gnome/shell/extensions/extension.js';

import {CopyText} from './copytext.js';
import {ManKeys} from './keys.js';

// Once per Shell start: enabling again (after a screen lock) must not close the view.
let liveStartHandled = false;

export default class ManLook extends Extension {
    enable() {
        this._injections = new InjectionManager();
        this._injections.overrideMethod(Dialog.Dialog.prototype, 'addButton', original => function (...args) {
            const button = original.apply(this, args);
            this._manAction?.remove_style_class_name('man-action');
            button.add_style_class_name('man-action');
            this._manAction = button;
            return button;
        });
        this._systemMonitorInSystemFolder();
        this._liveSessionStartsOnDesktop();
        this._glassAlwaysLoaded();
        this._notificationsLikeMac();
        this._quickLookCentred();
        this._keys = new ManKeys();
        this._keys.enable();
        this._copyText = new CopyText();
        this._copyText.enable();
    }

    // Notifications in the top right corner, sliding in from the side and back out,
    // as on a Mac. (The Shell shows them at the top centre, dropping down.)
    _notificationsLikeMac() {
        const tray = Main.messageTray;
        this._bannerAlignment = tray.bannerAlignment;
        tray.bannerAlignment = Clutter.ActorAlign.END;
        tray._bannerBin.add_style_class_name('man-banners');
        const State = MessageTray.State;
        const SLIDE_IN = 420;
        const SLIDE_OUT = 300;
        this._injections.overrideMethod(MessageTray.MessageTray.prototype, '_showNotification', original =>
            function (...args) {
                original.apply(this, args);
                // The Shell starts the banner above the screen and drops it; start it
                // at its place instead, outside the right edge, and slide it in.
                const bin = this._bannerBin;
                bin.remove_transition('y');
                bin.y = 0;
                bin.translation_x = Math.max(bin.width, 360) + 40;
                bin.ease({
                    translation_x: 0,
                    duration: SLIDE_IN,
                    mode: Clutter.AnimationMode.EASE_OUT_EXPO,
                });
            });
        this._injections.overrideMethod(MessageTray.MessageTray.prototype, '_hideNotification', () =>
            function (animate) {
                this._notificationFocusGrabber.ungrabFocus();
                this._banner.disconnectObject(this);
                this._resetNotificationLeftTimeout();
                this._bannerBin.remove_all_transitions();

                const duration = animate ? SLIDE_OUT : 0;
                this._notificationState = State.HIDING;
                this._bannerBin.ease({
                    opacity: 0,
                    duration,
                    mode: Clutter.AnimationMode.EASE_IN_QUAD,
                });
                this._bannerBin.ease({
                    translation_x: this._bannerBin.width + 40,
                    duration,
                    mode: Clutter.AnimationMode.EASE_IN_CUBIC,
                    onStopped: () => {
                        this._bannerBin.translation_x = 0;
                        this._notificationState = State.HIDDEN;
                        this._hideNotificationCompleted();
                        this._updateState();
                    },
                });
            });
    }

    // Quick Look (Space in Files) changes its size with every file: it stays in the middle.
    _quickLookCentred() {
        global.display.connectObject('window-created', (_d, window) => {
            const centre = () => {
                if (window.get_wm_class() !== 'org.gnome.NautilusPreviewer' || window.is_maximized() || window.is_fullscreen())
                    return;
                const area = window.get_work_area_current_monitor(), rect = window.get_frame_rect();
                window.move_frame(false, area.x + Math.max(0, (area.width - rect.width) >> 1),
                    area.y + Math.max(0, (area.height - rect.height) >> 1));
            };
            let size = '';
            window.connectObject('size-changed', () => {
                const rect = window.get_frame_rect();
                if (`${rect.width}x${rect.height}` !== size) {
                    size = `${rect.width}x${rect.height}`;
                    centre();
                }
            }, this);
        }, this);
    }

    // MAN Glass decides itself whether the glass look is on (Settings > Appearance >
    // Glass Effects has Off). Accounts that changed their list of desktop parts before
    // it existed would never load it: add it once.
    _glassAlwaysLoaded() {
        const enabled = global.settings.get_strv('enabled-extensions');
        const add = ['man-glass@man.invalid', 'man-focus@man.invalid', 'man-widgets@man.invalid']
            .filter(u => !enabled.includes(u) && Main.extensionManager.lookup(u));
        if (add.length)
            global.settings.set_strv('enabled-extensions', [...enabled, ...add]);
        this._barOnce();
    }

    // MAN's new desktop: the bar at the bottom instead of the top bar and the dock.
    // Once per account (a mark in ~/.local/share/man); after that the choice in
    // Settings > Multitasking stays the user's.
    _barOnce() {
        const bar = 'man-bar@man.invalid';
        const mark = GLib.build_filenamev([GLib.get_user_data_dir(), 'man', 'desktop-bar-v1']);
        if (GLib.file_test(mark, GLib.FileTest.EXISTS) || !Main.extensionManager.lookup(bar))
            return;
        const enabled = global.settings.get_strv('enabled-extensions')
            .filter(u => u !== 'man-dock@man.invalid' && u !== bar);
        global.settings.set_strv('enabled-extensions', [...enabled, bar]);
        try {
            GLib.mkdir_with_parents(GLib.path_get_dirname(mark), 0o755);
            GLib.file_set_contents(mark, '');
        } catch {
        }
    }

    // The live session opens MAN Installer at login. GNOME starts a session in the
    // Activities view, where the first click on that window only closes the view,
    // so "Install MAN…" seemed to need two clicks. Only the live session's account:
    // installed systems start as GNOME does.
    _liveSessionStartsOnDesktop() {
        if (liveStartHandled || GLib.get_user_name() !== 'MANInstaller')
            return;
        liveStartHandled = true;
        const leave = () => {
            if (Main.overview.visible)
                Main.overview.hide();
        };
        // Extensions are enabled while the Shell starts, sometimes before its
        // start-up animation decides on the overview, sometimes after.
        if (!Main.layoutManager._startingUp) {
            leave();
            return;
        }
        if (Main.sessionMode.hasOverview) {
            Main.sessionMode.hasOverview = false;
            this._overviewHeldBack = true;
        }
        Main.layoutManager.connectObject('startup-complete', () => {
            Main.layoutManager.disconnectObject(this);
            if (this._overviewHeldBack)
                Main.sessionMode.hasOverview = true;
            this._overviewHeldBack = false;
            leave();
        }, this);
    }

    // The Shell puts its old system monitor in the System folder of a new user's app grid.
    // MAN's is Resources. Once only: afterwards the folder is the user's to change.
    _systemMonitorInSystemFolder() {
        const folder = new Gio.Settings({
            schema_id: 'org.gnome.desktop.app-folders.folder',
            path: '/org/gnome/desktop/app-folders/folders/System/',
        });
        const apps = folder.get_strv('apps');
        if (apps.includes('org.gnome.SystemMonitor.desktop'))
            folder.set_strv('apps', apps.map(a => a === 'org.gnome.SystemMonitor.desktop' ? 'org.gnome.Resources.desktop' : a));
    }

    disable() {
        global.display.disconnectObject(this);
        for (const actor of global.get_window_actors())
            actor.meta_window?.disconnectObject(this);
        this._copyText?.disable();
        this._copyText = null;
        this._keys?.disable();
        this._keys = null;
        Main.layoutManager.disconnectObject(this);
        if (this._overviewHeldBack)
            Main.sessionMode.hasOverview = true;
        this._overviewHeldBack = false;
        this._injections.clear();
        this._injections = null;
        Main.messageTray.bannerAlignment = this._bannerAlignment ?? Clutter.ActorAlign.CENTER;
        Main.messageTray._bannerBin.remove_style_class_name('man-banners');
    }
}
