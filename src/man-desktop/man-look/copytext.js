// Copy Text: a button in the screenshot tool (and Super+Shift+T, and the app "Copy Text")
// that copies the text in the selected part of the screen, or in a picture file. The
// reading is done by man-copy-text (src/man-copy-text), on this computer.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as MessageTray from 'resource:///org/gnome/shell/ui/messageTray.js';

import {t} from './words.js';

const TOOL = '/usr/libexec/man/man-copy-text';
const IFACE = `<node><interface name="com.man.CopyText">
  <method name="Select"/>
  <method name="FromFile"><arg type="s" name="path" direction="in"/></method>
</interface></node>`;

export class CopyText {
    enable() {
        if (!GLib.file_test(TOOL, GLib.FileTest.IS_EXECUTABLE))
            return;
        this._on = true;
        const ui = Main.screenshotUI;
        this._button = new St.Button({
            style_class: 'man-copy-text', can_focus: true, x_align: Clutter.ActorAlign.CENTER, accessible_name: t('Copy Text'), label: t('Copy Text'),
        });
        this._button.connect('clicked', () => this._capture().catch(e => console.warn(`Copy Text: ${e.message}`)));
        ui._panel.add_child(this._button);
        // Only for pictures of a part of the screen or a screen, not for recordings.
        const sync = () => (this._button.visible = ui._shotButton.checked && !ui._windowButton.checked);
        ui._shotButton.connectObject('notify::checked', sync, this);
        ui._windowButton.connectObject('notify::checked', sync, this);
        sync();

        this._settings = new Gio.Settings({schema_id: 'com.man.desktop.copy-text'});
        Main.wm.addKeybinding('copy-text', this._settings, Meta.KeyBindingFlags.IGNORE_AUTOREPEAT,
            Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW, () => this.Select());
        this._dbus = Gio.DBusExportedObject.wrapJSObject(IFACE, this);
        this._dbus.export(Gio.DBus.session, '/com/man/CopyText');
    }

    disable() {
        if (!this._on)
            return;
        this._on = false;
        Main.wm.removeKeybinding('copy-text');
        Main.screenshotUI._shotButton.disconnectObject(this);
        Main.screenshotUI._windowButton.disconnectObject(this);
        this._dbus.unexport();
        this._button.destroy();
        this._settings = this._dbus = this._button = null;
    }

    /// Opens the screenshot tool with "selection" chosen.
    Select() {
        Main.screenshotUI.open().then(() => (Main.screenshotUI._selectionButton.checked = true)).catch(logError);
    }

    FromFile(path) {
        this._read(path);
    }

    async _capture() {
        const ui = Main.screenshotUI;
        const texture = ui._stageScreenshot.get_content()?.get_texture();
        if (!texture)
            return;
        const [x, y, w, h] = ui._getSelectedGeometry(true);
        const path = GLib.build_filenamev([GLib.get_user_runtime_dir(), `man-copy-text-${GLib.uuid_string_random()}.png`]);
        const file = Gio.File.new_for_path(path);
        const stream = file.create(Gio.FileCreateFlags.PRIVATE, null);
        try {
            await Shell.Screenshot.composite_to_stream(texture, x, y, w, h, ui._scale, null, 0, 0, 1, stream);
        } finally {
            stream.close(null);
            ui.close();
        }
        this._read(path, () => file.delete_async(GLib.PRIORITY_DEFAULT, null, null));
    }

    _read(path, done = () => {}) {
        const process = Gio.Subprocess.new([TOOL, path], Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_SILENCE);
        process.communicate_utf8_async(null, null, (p, result) => {
            done();
            let answer = {};
            try {
                answer = JSON.parse(p.communicate_utf8_finish(result)[1]);
            } catch {
            }
            if (!this._on)
                return;
            if (answer.error)
                console.warn(`Copy Text: ${answer.error}`);
            if (answer.text) {
                St.Clipboard.get_default().set_text(St.ClipboardType.CLIPBOARD, answer.text);
                this._tell(t('Text copied'), answer.text.replace(/\s+/g, ' ').slice(0, 160));
            } else {
                this._tell(t('No text found'), t('Select a part of the screen with clear text.'));
            }
        });
    }

    _tell(title, body) {
        const source = new MessageTray.Source({title: t('Copy Text'), iconName: 'edit-copy-symbolic'});
        Main.messageTray.add(source);
        source.addNotification(new MessageTray.Notification({source, title, body, isTransient: true}));
    }
}
