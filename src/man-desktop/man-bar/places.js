// Next to the apps: the drives that are plugged in (USB sticks, memory cards, discs) and the
// Trash. A click opens the folder in Files; a right click offers Eject or Empty Trash.
// Emptying is done by Files itself, which asks first.
// Words come from Files' own translations, so every language has them.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import St from 'gi://St';

import * as Dash from 'resource:///org/gnome/shell/ui/dash.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import * as ShellMountOperation from 'resource:///org/gnome/shell/ui/shellMountOperation.js';

const LABEL_DELAY = 300;

// "Empty _Trash…" -> "Empty Trash…", "取り出す(_E)" -> "取り出す"
const files = text => GLib.dgettext('nautilus', text).replace(/\s*\(_.\)/, '').replace('_', '');

const Place = GObject.registerClass(
class Place extends Dash.DashItemContainer {
    _init(name, gicon, size) {
        super._init();
        this._button = new St.Button({
            style_class: 'man-bar-place',
            can_focus: true,
            button_mask: St.ButtonMask.ONE | St.ButtonMask.THREE,
        });
        this._icon = new St.Icon({gicon, icon_size: size});
        this._button.set_child(this._icon);
        this.setChild(this._button);
        this.setLabelText(name);
        this.menu = new PopupMenu.PopupMenu(this._button, 0.5, St.Side.TOP);
        this.menu.actor.hide();
        Main.uiGroup.add_child(this.menu.actor);
        Main.panel.menuManager.addMenu(this.menu);
        this._button.connect('clicked', (_b, button) => {
            this._noLabel();
            if (button === 3)
                this.menu.toggle();
            else
                this.open();
        });
        this._button.connect('popup-menu', () => {
            this._noLabel();
            this.menu.open();
        });
        this._button.connect('notify::hover', () => {
            this._noLabel();
            if (this._button.hover && !this.menu.isOpen) {
                this._labelId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, LABEL_DELAY, () => {
                    this._labelId = 0;
                    this.showLabel();
                    return GLib.SOURCE_REMOVE;
                });
            }
        });
        this.connect('destroy', () => {
            if (this._labelId)
                GLib.source_remove(this._labelId);
            this._labelId = 0;
            this.menu.destroy();
        });
        this.show(false);
    }

    _noLabel() {
        if (this._labelId)
            GLib.source_remove(this._labelId);
        this._labelId = 0;
        if (this.label.visible)
            this.hideLabel();
    }

    setSize(size) {
        this._icon.icon_size = size;
    }

    openUri(uri) {
        Main.overview.hide();
        Gio.AppInfo.launch_default_for_uri_async(uri, global.create_app_launch_context(0, -1), null, (_o, result) => {
            try {
                Gio.AppInfo.launch_default_for_uri_finish(result);
            } catch (e) {
                Main.notifyError(this._labelText, e.message);
            }
        });
    }
});

const Trash = GObject.registerClass(
class Trash extends Place {
    _init(size) {
        super._init(files('Trash'), new Gio.ThemedIcon({name: 'user-trash'}), size);
        this.menu.addAction(files('_Open'), () => this.open());
        this._empty = this.menu.addAction(files('Empty _Trash…'), () => this._emptyTrash());
        this._file = Gio.File.new_for_uri('trash:///');
        this._cancel = new Gio.Cancellable();
        try {
            this._monitor = this._file.monitor_directory(Gio.FileMonitorFlags.NONE, null);
            this._monitor.connect('changed', () => this._queueSync());
        } catch {
        }
        this.connect('destroy', () => {
            this._cancel.cancel();
            this._monitor?.cancel();
            if (this._syncId)
                GLib.source_remove(this._syncId);
        });
        this._sync();
    }

    open() {
        this.openUri('trash:///');
    }

    // Emptying a full Trash sends one signal per file: look once they stop for a moment.
    _queueSync() {
        this._syncId ||= GLib.timeout_add(GLib.PRIORITY_LOW, 250, () => {
            this._syncId = 0;
            this._sync();
            return GLib.SOURCE_REMOVE;
        });
    }

    _sync() {
        this._file.query_info_async('trash::item-count', Gio.FileQueryInfoFlags.NONE, GLib.PRIORITY_LOW,
            this._cancel, (file, result) => {
                let count = 0;
                try {
                    count = file.query_info_finish(result).get_attribute_uint32('trash::item-count');
                } catch (e) {
                    if (e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED))
                        return;
                }
                this._icon.gicon = new Gio.ThemedIcon({name: count ? 'user-trash-full' : 'user-trash'});
                this._empty.setSensitive(count > 0);
            });
    }

    _emptyTrash() {
        Gio.DBus.session.call('org.gnome.Nautilus', '/org/gnome/Nautilus/FileOperations2',
            'org.gnome.Nautilus.FileOperations2', 'EmptyTrash',
            new GLib.Variant('(ba{sv})', [true, {}]), null, Gio.DBusCallFlags.NONE, -1, null,
            (bus, result) => {
                try {
                    bus.call_finish(result);
                } catch (e) {
                    console.warn(`MAN Bar: Empty Trash: ${e.message}`);
                    this.open();
                }
            });
    }
});

const Drive = GObject.registerClass(
class Drive extends Place {
    _init(mount, size) {
        super._init(mount.get_name(), mount.get_icon(), size);
        this._mount = mount;
        this.menu.addAction(files('_Open'), () => this.open());
        this.menu.addAction(mount.can_eject() ? files('_Eject') : files('_Unmount'), () => this._eject());
    }

    open() {
        this.openUri(this._mount.get_root().get_uri());
    }

    // The Shell's own dialog asks when a program still uses the drive.
    _eject() {
        const mount = this._mount;
        const operation = new ShellMountOperation.ShellMountOperation(mount);
        const verb = mount.can_eject() ? 'eject' : 'unmount';
        mount[`${verb}_with_operation`](Gio.MountUnmountFlags.NONE, operation.mountOp, null, (_m, result) => {
            operation.close();
            try {
                mount[`${verb}_with_operation_finish`](result);
            } catch (e) {
                if (!e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.FAILED_HANDLED))
                    Main.notifyError(mount.get_name(), e.message);
            }
        });
    }
});

export class Places {
    constructor() {
        this.actor = new St.BoxLayout({style_class: 'man-bar-places', y_align: Clutter.ActorAlign.CENTER});
        this.actor.add_child(new St.Widget({style_class: 'man-bar-separator', y_align: Clutter.ActorAlign.CENTER}));
        this._drives = new Map();
        this._size = 32;
        this._volumes = Gio.VolumeMonitor.get();
        this._volumes.connectObject(
            'mount-added', () => this._sync(),
            'mount-changed', () => this._sync(),
            'mount-removed', () => this._sync(), this);
    }

    set(showDrives, showTrash, size) {
        this._showDrives = showDrives;
        this._showTrash = showTrash;
        this._size = size;
        this._sync();
        for (const place of [...this._drives.values(), this._trash])
            place?.setSize(size);
    }

    // Only what can be taken out: no system disks, cloud drives or network folders.
    _wanted() {
        if (!this._showDrives)
            return [];
        return this._volumes.get_mounts().filter(mount => {
            if (mount.is_shadowed())
                return false;
            const drive = mount.get_drive();
            return drive && (drive.is_removable() || mount.can_eject());
        });
    }

    _sync() {
        const wanted = this._wanted();
        const keys = new Set(wanted.map(m => m.get_root().get_uri()));
        for (const [key, place] of this._drives) {
            if (!keys.has(key)) {
                this._drives.delete(key);
                place.destroy();
            }
        }
        for (const mount of wanted) {
            const key = mount.get_root().get_uri();
            if (!this._drives.has(key)) {
                const place = new Drive(mount, this._size);
                this._drives.set(key, place);
                this.actor.insert_child_at_index(place, this._drives.size);
            }
        }
        if (this._showTrash && !this._trash) {
            this._trash = new Trash(this._size);
            this.actor.add_child(this._trash);
        } else if (!this._showTrash && this._trash) {
            this._trash.destroy();
            this._trash = null;
        }
        this.actor.visible = this._drives.size > 0 || !!this._trash;
    }

    destroy() {
        this._volumes.disconnectObject(this);
        this._drives.clear();
        this._trash = null;
        this.actor.destroy();
    }
}
