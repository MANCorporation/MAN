#!/usr/bin/python3
# mpris-mock.py TITLE ARTURL [Playing|Paused] [DESKTOP-ENTRY]: a fake music player on D-Bus,
# to test the MAN Bar's "what is playing" pill.
import sys
from gi.repository import Gio, GLib

title, art = sys.argv[1], sys.argv[2]
status = sys.argv[3] if len(sys.argv) > 3 else 'Playing'
entry = sys.argv[4] if len(sys.argv) > 4 else 'org.gnome.Music'
XML = '''<node>
<interface name="org.mpris.MediaPlayer2"><property name="Identity" type="s" access="read"/>
<property name="DesktopEntry" type="s" access="read"/><method name="Raise"/><method name="Quit"/></interface>
<interface name="org.mpris.MediaPlayer2.Player"><method name="PlayPause"/>
<property name="PlaybackStatus" type="s" access="read"/><property name="Metadata" type="a{sv}" access="read"/></interface>
</node>'''
node = Gio.DBusNodeInfo.new_for_xml(XML)
state = {'status': status}

def get_prop(conn, sender, path, iface, prop):
    if prop == 'Identity':
        return GLib.Variant('s', 'Mock')
    if prop == 'DesktopEntry':
        return GLib.Variant('s', entry)
    if prop == 'PlaybackStatus':
        return GLib.Variant('s', state['status'])
    if prop == 'Metadata':
        md = {'xesam:title': GLib.Variant('s', title), 'xesam:artist': GLib.Variant('as', ['MAN']),
              'mpris:trackid': GLib.Variant('o', '/mock/1')}
        if art:
            md['mpris:artUrl'] = GLib.Variant('s', art)
        return GLib.Variant('a{sv}', md)

def call(conn, sender, path, iface, method, params, inv):
    if method == 'PlayPause':
        state['status'] = 'Paused' if state['status'] == 'Playing' else 'Playing'
        conn.emit_signal(None, path, 'org.freedesktop.DBus.Properties', 'PropertiesChanged',
                         GLib.Variant('(sa{sv}as)', (iface, {'PlaybackStatus': GLib.Variant('s', state['status'])}, [])))
    inv.return_value(None)

def acquired(conn, name):
    for i in node.interfaces:
        conn.register_object('/org/mpris/MediaPlayer2', i, call, get_prop, None)

Gio.bus_own_name(Gio.BusType.SESSION, 'org.mpris.MediaPlayer2.mock', 0, acquired, None, None)
GLib.MainLoop().run()
