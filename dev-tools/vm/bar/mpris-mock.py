#!/usr/bin/python3
# mpris-mock.py TITLE ARTURL [Playing|Paused] [DESKTOP-ENTRY] [SECONDS]: a fake music player on
# D-Bus, to test the MAN Bar's "what is playing" pill and its small player. It has a playlist of
# three songs of SECONDS (default 200) each; it keeps time, can seek, skip and play/pause, and
# logs every call to stdout.
import sys, time
from gi.repository import Gio, GLib

title, art = sys.argv[1], sys.argv[2]
status = sys.argv[3] if len(sys.argv) > 3 else 'Playing'
entry = sys.argv[4] if len(sys.argv) > 4 else 'org.gnome.Music'
length = float(sys.argv[5]) if len(sys.argv) > 5 else 200.0
PATH = '/org/mpris/MediaPlayer2'
XML = '''<node>
<interface name="org.mpris.MediaPlayer2"><property name="Identity" type="s" access="read"/>
<property name="DesktopEntry" type="s" access="read"/><property name="CanRaise" type="b" access="read"/>
<method name="Raise"/><method name="Quit"/></interface>
<interface name="org.mpris.MediaPlayer2.Player"><method name="PlayPause"/><method name="Play"/><method name="Pause"/>
<method name="Next"/><method name="Previous"/>
<method name="Seek"><arg name="Offset" type="x" direction="in"/></method>
<method name="SetPosition"><arg name="TrackId" type="o" direction="in"/><arg name="Position" type="x" direction="in"/></method>
<signal name="Seeked"><arg name="Position" type="x"/></signal>
<property name="PlaybackStatus" type="s" access="read"/><property name="Metadata" type="a{sv}" access="read"/>
<property name="Position" type="x" access="read"/><property name="Rate" type="d" access="read"/>
<property name="CanGoNext" type="b" access="read"/><property name="CanGoPrevious" type="b" access="read"/>
<property name="CanSeek" type="b" access="read"/><property name="CanPlay" type="b" access="read"/>
<property name="CanPause" type="b" access="read"/><property name="CanControl" type="b" access="read"/></interface>
</node>'''
node = Gio.DBusNodeInfo.new_for_xml(XML)
st = {'status': status, 'track': 0, 'base': 0.0, 'at': time.monotonic(), 'conn': None}
NAMES = [title, title + ' (second song)', title + ' (third song)']


def position():
    p = st['base'] + (time.monotonic() - st['at'] if st['status'] == 'Playing' else 0)
    return min(p, length)


def set_position(p):
    st['base'], st['at'] = max(0.0, min(p, length)), time.monotonic()


def metadata():
    md = {'xesam:title': GLib.Variant('s', NAMES[st['track']]), 'xesam:artist': GLib.Variant('as', ['MAN']),
          'xesam:album': GLib.Variant('s', 'Test Album'),
          'mpris:trackid': GLib.Variant('o', f'/mock/track/{st["track"]}'),
          'mpris:length': GLib.Variant('x', int(length * 1e6))}
    if art:
        md['mpris:artUrl'] = GLib.Variant('s', art)
    return md


def props():
    return {'PlaybackStatus': GLib.Variant('s', st['status']), 'Metadata': GLib.Variant('a{sv}', metadata()),
            'CanGoNext': GLib.Variant('b', st['track'] < 2), 'CanGoPrevious': GLib.Variant('b', True),
            'CanSeek': GLib.Variant('b', True), 'CanPlay': GLib.Variant('b', True),
            'CanPause': GLib.Variant('b', True), 'CanControl': GLib.Variant('b', True),
            'Rate': GLib.Variant('d', 1.0)}


def changed(*keys):
    p = props()
    st['conn'].emit_signal(None, PATH, 'org.freedesktop.DBus.Properties', 'PropertiesChanged',
                           GLib.Variant('(sa{sv}as)', ('org.mpris.MediaPlayer2.Player', {k: p[k] for k in keys}, [])))


def seeked():
    st['conn'].emit_signal(None, PATH, 'org.mpris.MediaPlayer2.Player', 'Seeked',
                           GLib.Variant('(x)', (int(position() * 1e6),)))


def get_prop(conn, sender, path, iface, prop):
    if prop == 'Identity':
        return GLib.Variant('s', 'Mock')
    if prop == 'DesktopEntry':
        return GLib.Variant('s', entry)
    if prop == 'CanRaise':
        return GLib.Variant('b', True)
    if prop == 'Position':
        return GLib.Variant('x', int(position() * 1e6))
    return props().get(prop)


def call(conn, sender, path, iface, method, params, inv):
    print('CALL', method, params.unpack() if params else '', flush=True)
    if method in ('PlayPause', 'Play', 'Pause'):
        set_position(position())
        new = {'PlayPause': 'Paused' if st['status'] == 'Playing' else 'Playing',
               'Play': 'Playing', 'Pause': 'Paused'}[method]
        st['status'] = new
        changed('PlaybackStatus')
    elif method in ('Next', 'Previous'):
        st['track'] = max(0, min(2, st['track'] + (1 if method == 'Next' else -1)))
        set_position(0)
        changed('Metadata', 'CanGoNext')
    elif method == 'Seek':
        set_position(position() + params.unpack()[0] / 1e6)
        seeked()
    elif method == 'SetPosition':
        track, pos = params.unpack()
        if track == f'/mock/track/{st["track"]}':
            set_position(pos / 1e6)
            seeked()
    inv.return_value(None)


def acquired(conn, name):
    st['conn'] = conn
    for i in node.interfaces:
        conn.register_object(PATH, i, call, get_prop, None)


Gio.bus_own_name(Gio.BusType.SESSION, 'org.mpris.MediaPlayer2.mock', 0, acquired, None, None)
GLib.MainLoop().run()
