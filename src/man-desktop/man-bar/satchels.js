// Satchels in the desktop: their pills in the MAN Bar and their keys.
//
// satchel-run (outside the app's sandbox) keeps one folder per open app in
// $XDG_RUNTIME_DIR/satchel-live: state.json says what the app wants to show, already
// checked, and clicks and keys go back through the socket "control".
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {glowStyle, makePill} from './pills.js';

const MAX_PILLS = 4;
const PROGRESS_MARGIN = 14;

class Satchel {
    constructor(dir, owner) {
        this._dir = dir;
        this._owner = owner;
        this._keys = new Map();
        this.state = {};
        const p = makePill('man-bar-satchel', null, '');
        this.actor = p.actor;
        this._icon = p.icon;
        this._label = p.label;
        // The line under the text: how far it is.
        const box = p.actor.get_child();
        p.actor.set_child(null);
        const stack = new St.Widget({layout_manager: new Clutter.BinLayout(), y_expand: true});
        stack.add_child(box);
        this._line = new St.Widget({style_class: 'man-bar-satchel-line', visible: false,
            x_align: Clutter.ActorAlign.START, y_align: Clutter.ActorAlign.END, x_expand: true, y_expand: true});
        stack.add_child(this._line);
        this.actor.set_child(stack);
        this.actor.connect('notify::width', () => this._drawLine());
        this.actor.connect('clicked', () => {
            this._present();
            this._tell({event: 'bar'});
        });
        this._monitor = dir.monitor_directory(Gio.FileMonitorFlags.NONE, null);
        this._monitor.connect('changed', () => this._queueRead());
        this._read();
    }

    _queueRead() {
        this._readId ||= GLib.timeout_add(GLib.PRIORITY_DEFAULT, 30, () => {
            this._readId = 0;
            this._read();
            return GLib.SOURCE_REMOVE;
        });
    }

    _read() {
        this._dir.get_child('state.json').load_contents_async(null, (file, res) => {
            if (!this.actor)
                return;
            try {
                const [, bytes] = file.load_contents_finish(res);
                this.state = JSON.parse(new TextDecoder().decode(bytes));
            } catch {
                return; // not written yet, or the app just ended
            }
            this._show();
            this._syncKeys();
        });
    }

    _show() {
        const {name, icon, pill} = this.state;
        this._owner.changed();
        if (!pill)
            return;
        this.actor.accessible_name = `${name}: ${pill.text}`;
        this._icon.gicon = pill.icon ? new Gio.ThemedIcon({name: pill.icon})
            : icon ? Gio.FileIcon.new(Gio.File.new_for_path(icon)) : new Gio.ThemedIcon({name: 'application-x-executable-symbolic'});
        this._label.text = pill.text;
        this._label.visible = !!pill.text;
        const hex = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(pill.color ?? '');
        const rgb = hex ? hex.slice(1).map(h => parseInt(h, 16)) : [120, 160, 255];
        this.actor.set_style(glowStyle(rgb));
        this._line.set_style(`background-color: rgb(${rgb.join(', ')});`);
        this._drawLine();
    }

    _drawLine() {
        const part = this.state.pill?.progress;
        this._line.visible = typeof part === 'number';
        if (this._line.visible)
            this._line.width = Math.max(2, Math.round((this.actor.width - 2 * PROGRESS_MARGIN) * part));
    }

    // Its window comes forward: the desktop may do that, the app alone may not.
    _present() {
        const id = this.state.id;
        const app = Shell.AppSystem.get_default().lookup_app(`satchel-${id}.desktop`);
        if (app?.get_n_windows())
            app.activate();
        else
            global.get_window_actors().map(a => a.meta_window).find(w => w.get_wm_class() === id)?.activate(global.get_current_time());
    }

    _tell(message) {
        const address = Gio.UnixSocketAddress.new(this._dir.get_child('control').get_path());
        new Gio.SocketClient().connect_async(address, null, (client, res) => {
            try {
                const c = client.connect_finish(res);
                c.get_output_stream().write_all(new TextEncoder().encode(`${JSON.stringify(message)}\n`), null);
                c.close(null);
            } catch (e) {
                console.warn(`MAN Bar: ${this.state.name} did not answer: ${e.message}`);
            }
        });
    }

    _syncKeys() {
        const wanted = JSON.stringify(this.state.shortcuts ?? []);
        if (wanted === this._wantedKeys)
            return;
        this._wantedKeys = wanted;
        this._dropKeys();
        for (const {id, keys} of this.state.shortcuts ?? []) {
            // NONE: the desktop or another app already uses these keys and keeps them.
            const action = global.display.grab_accelerator(keys, Meta.KeyBindingFlags.IGNORE_AUTOREPEAT);
            if (action === Meta.KeyBindingAction.NONE) {
                this._tell({event: 'shortcut-taken', id});
                continue;
            }
            Main.wm.allowKeybinding(Meta.external_binding_name_for_action(action), Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW);
            this._keys.set(action, id);
        }
    }

    _dropKeys() {
        for (const action of this._keys.keys())
            global.display.ungrab_accelerator(action);
        this._keys.clear();
    }

    pressed(action) {
        const id = this._keys.get(action);
        if (id !== undefined)
            this._tell({event: 'shortcut', id});
    }

    destroy() {
        this._dropKeys();
        this._monitor.cancel();
        if (this._readId)
            GLib.source_remove(this._readId);
        this.actor.destroy();
        this.actor = null;
    }
}

export class SatchelPills {
    constructor() {
        this.actor = new St.BoxLayout({style_class: 'man-bar-satchels', visible: false});
        this._apps = new Map();
        const path = GLib.build_filenamev([GLib.get_user_runtime_dir(), 'satchel-live']);
        GLib.mkdir_with_parents(path, 0o700);
        this._dir = Gio.File.new_for_path(path);
        this._monitor = this._dir.monitor_directory(Gio.FileMonitorFlags.NONE, null);
        this._monitor.connect('changed', () => this._sync());
        global.display.connectObject('accelerator-activated',
            (_d, action) => this._apps.forEach(a => a.pressed(action)), this);
        this._sync();
    }

    _sync() {
        const there = new Set();
        try {
            const list = this._dir.enumerate_children('standard::name', Gio.FileQueryInfoFlags.NONE, null);
            for (let i = list.next_file(null); i; i = list.next_file(null)) {
                // Left behind by an app that was killed: its process is gone.
                if (/^\d+$/.test(i.get_name()) && GLib.file_test(`/proc/${i.get_name()}`, GLib.FileTest.EXISTS))
                    there.add(i.get_name());
            }
            list.close(null);
        } catch (e) {
            console.warn(`MAN Bar: ${e.message}`);
        }
        for (const [pid, app] of this._apps) {
            if (!there.has(pid)) {
                this._apps.delete(pid);
                app.destroy();
            }
        }
        for (const pid of there) {
            if (!this._apps.has(pid)) {
                const app = new Satchel(this._dir.get_child(pid), this);
                this._apps.set(pid, app);
                this.actor.add_child(app.actor);
            }
        }
        this.changed();
    }

    changed() {
        let n = 0;
        for (const app of this._apps.values())
            app.actor.visible = !!app.state.pill && n++ < MAX_PILLS;
        this.actor.visible = n > 0;
    }

    destroy() {
        global.display.disconnectObject(this);
        this._monitor.cancel();
        this._apps.forEach(a => a.destroy());
        this._apps.clear();
        this.actor.destroy();
    }
}
