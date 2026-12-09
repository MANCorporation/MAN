// probe2.js NAME: watch an MPRIS player's property changes for 6 s, as the MAN Bar does
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
const loop = new GLib.MainLoop(null, false);
const p = Gio.DBusProxy.new_sync(Gio.DBus.session, Gio.DBusProxyFlags.GET_INVALIDATED_PROPERTIES, null, ARGV[0],
    '/org/mpris/MediaPlayer2', 'org.mpris.MediaPlayer2.Player', null);
print('start', p.get_cached_property('PlaybackStatus')?.unpack());
p.connect('g-properties-changed', (_p, changed) => print('changed', JSON.stringify(Object.keys(changed.deep_unpack())), p.get_cached_property('PlaybackStatus')?.unpack()));
p.connect('g-signal', (_p, s, name) => print('signal', name));
GLib.timeout_add(0, 6000, () => loop.quit());
loop.run();
