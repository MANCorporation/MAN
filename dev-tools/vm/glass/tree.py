import gi
gi.require_version('Gtk','4.0'); gi.require_version('Adw','1')
from gi.repository import Gtk, Adw, GLib
app=Adw.Application(application_id='x.tree')
def dump(w,d=0):
    print('  '*d+w.get_css_name()+''.join('.'+c for c in w.get_css_classes())+' '+type(w).__name__)
    c=w.get_first_child()
    while c: dump(c,d+1); c=c.get_next_sibling()
def act(a):
    w=Adw.ApplicationWindow(application=a)
    tv=Adw.ToolbarView(); tv.add_top_bar(Adw.HeaderBar()); tv.set_content(Gtk.Label(label='x')); tv.add_bottom_bar(Gtk.ActionBar())
    sv=Adw.NavigationSplitView(); 
    w.set_content(tv); w.present()
    def go():
        dump(w); a.quit()
    GLib.timeout_add(500,go)
app.connect('activate',act); app.run()
