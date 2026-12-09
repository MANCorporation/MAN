// Only in the trailer filming VM: GNOME turns animations off when it draws
// without a graphics card (the VM). Turn them back on for filming, and slow
// them down by the factor in /etc/film-slow (sped up again in the edit).
import St from 'gi://St';
import GLib from 'gi://GLib';
import Gio from 'gi://Gio';
export default class Film {
    enable() {
        const s = St.Settings.get();
        this._on = true; s.uninhibit_animations();
        const apply = () => {
            try {
                const [, b] = GLib.file_get_contents('/etc/film-slow');
                s.slow_down_factor = parseFloat(new TextDecoder().decode(b)) || 1;
            } catch { s.slow_down_factor = 1; }
            GLib.file_set_contents('/tmp/film.log', `anim=${s.enable_animations} slow=${s.slow_down_factor}\n`);
        };
        apply();
        this._mon = Gio.File.new_for_path('/etc/film-slow').monitor_file(Gio.FileMonitorFlags.NONE, null);
        this._mon.connect('changed', apply);
    }
    disable() {
        if (this._on) St.Settings.get().inhibit_animations();
        this._mon?.cancel(); this._mon = null; this._on = false;
    }
}
