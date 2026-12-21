// MAN shortcut keys, the desktop's part (the keys themselves are man-keysd's, see
// src/man-keys): tells man-keysd whether the focused window is a terminal (there the
// Mac style shortcut key copies with Ctrl+Shift+C and so on, and "." stops a program),
// and when a Mac keyboard is plugged in while the shortcut key is not Command, offers
// to use Command (once per keyboard and login).
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as MessageTray from 'resource:///org/gnome/shell/ui/messageTray.js';

const SOCKET = '/run/man-keys.sock';
const TERMINALS = new Set(['org.gnome.Console', 'kgx', 'org.gnome.Ptyxis', 'ptyxis', 'org.gnome.Terminal',
    'gnome-terminal-server', 'xterm', 'XTerm', 'Alacritty', 'kitty', 'foot', 'com.raggesilver.BlackBox',
    'org.wezfurlong.wezterm', 'konsole', 'org.kde.konsole', 'com.mitchellh.ghostty', 'tilix', 'com.gexperts.Tilix',
    'terminator', 'Terminator', 'xfce4-terminal']);

function t(s) {
    const m = GLib.dgettext('man-settings', s);
    return m !== s ? m : GLib.dgettext('gnome-shell', s);
}

/// One request to man-keysd; resolves to its answer line ('' when it is not there).
export function request(text) {
    return new Promise(resolve => {
        const client = new Gio.SocketClient();
        client.connect_async(Gio.UnixSocketAddress.new(SOCKET), null, (c, res) => {
            let conn;
            try {
                conn = c.connect_finish(res);
            } catch {
                resolve('');
                return;
            }
            conn.get_output_stream().write_all_async(new TextEncoder().encode(`${text}\n`),
                GLib.PRIORITY_DEFAULT, null, (out, r) => {
                    try {
                        out.write_all_finish(r);
                    } catch {
                        resolve('');
                        return;
                    }
                    const input = new Gio.DataInputStream({base_stream: conn.get_input_stream()});
                    input.read_line_async(GLib.PRIORITY_DEFAULT, null, (i, r2) => {
                        let line = '';
                        try {
                            const [bytes] = i.read_line_finish_utf8(r2);
                            line = bytes ?? '';
                        } catch {
                        }
                        conn.close(null);
                        resolve(line);
                    });
                });
        });
    });
}

export class ManKeys {
    enable() {
        this._terminal = null;
        global.display.connectObject('notify::focus-window', () => this._focusChanged(), this);
        this._focusChanged();
        this._asked = new Set();
        this._seat().connectObject('device-added', (_s, device) => this._deviceAdded(device), this);
    }

    _seat() {
        return global.stage.context.get_backend().get_default_seat();
    }

    _focusChanged() {
        const win = global.display.focus_window;
        const ids = [win?.get_wm_class(), win?.get_wm_class_instance(), win?.get_sandboxed_app_id?.(),
            win?.get_gtk_application_id?.()];
        const terminal = ids.some(id => id && TERMINALS.has(id));
        if (terminal === this._terminal)
            return;
        this._terminal = terminal;
        request(`app ${terminal ? 'terminal' : 'normal'}`).catch(() => {});
    }

    async _deviceAdded(device) {
        if (device.get_device_type() !== Clutter.InputDeviceType.KEYBOARD_DEVICE ||
            (device.get_vendor_id() ?? '').toLowerCase() !== '05ac')
            return;
        const name = device.get_device_name() ?? '';
        if (this._asked.has(name) || /trackpad|mouse/i.test(name))
            return;
        this._asked.add(name);
        let info;
        try {
            info = JSON.parse(await request('info'));
        } catch {
            return;
        }
        if (!this._asked || info.shortcut === 'super')
            return;
        const source = new MessageTray.Source({title: t('Keyboard'), iconName: 'input-keyboard-symbolic'});
        Main.messageTray.add(source);
        const n = new MessageTray.Notification({source, title: t('Mac keyboard connected'),
            body: t('Use the Command key for shortcuts (copy, paste, undo…), as on a Mac?'),
            iconName: 'input-keyboard-symbolic'});
        n.addAction(t('Use Command'), () => {
            const superKey = info.super === 'super' ? 'ctrl' : info.super;
            request(`set super ${superKey}`).catch(() => {});
        });
        n.addAction(t('Not Now'), () => {});
        source.addNotification(n);
    }

    disable() {
        global.display.disconnectObject(this);
        this._seat().disconnectObject(this);
        this._asked = null;
        if (this._terminal)
            request('app normal').catch(() => {});
        this._terminal = null;
    }
}
