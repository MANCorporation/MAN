import gi, sys
gi.require_version('Gtk','4.0'); gi.require_version('Adw','1')
from gi.repository import Gtk, Adw, GLib, Gdk
app=Adw.Application(application_id='x.wst2')
def act(a):
    w=Adw.ApplicationWindow(application=a, default_width=500, default_height=400)
    lab=Gtk.Label(label='corner test'); w.set_content(lab); w.present()
    def go():
        node=w.get_first_child()
        print('child', node.get_css_name(), node.get_css_classes())
        # computed border radius via style context is not exposed; report sizes
        print('window', w.get_width(), w.get_height())
    GLib.timeout_add(1500,go)
    GLib.timeout_add(20000,lambda: a.quit())
app.connect('activate',act); app.run()
