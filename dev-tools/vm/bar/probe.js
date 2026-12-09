// probe.js: what the MAN Bar's media pill sees of an MPRIS player (gjs -m probe.js NAME)
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
const name = ARGV[0];
const loop = new GLib.MainLoop(null, false);
Gio.DBusProxy.new(Gio.DBus.session, Gio.DBusProxyFlags.GET_INVALIDATED_PROPERTIES, null, name,
    '/org/mpris/MediaPlayer2', 'org.mpris.MediaPlayer2.Player', null, (_o, res) => {
        try {
            const p = Gio.DBusProxy.new_finish(res);
            print('owner', p.g_name_owner, 'status', p.get_cached_property('PlaybackStatus')?.unpack());
            print('names', p.get_cached_property_names());
        } catch (e) {
            print('ERR', e.message);
        }
        loop.quit();
    });
loop.run();
