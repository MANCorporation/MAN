# sheet.py OUT COLUMNS WIDTH FILE...: pictures side by side
import sys,gi
gi.require_version('GdkPixbuf','2.0')
from gi.repository import GdkPixbuf as G
out,cols,w,files=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]),sys.argv[4:]
ps=[G.Pixbuf.new_from_file(f) for f in files]; ps=[p.scale_simple(w,p.get_height()*w//p.get_width(),2) for p in ps]
h=max(p.get_height() for p in ps); o=G.Pixbuf.new(0,False,8,cols*w,-(-len(ps)//cols)*h); o.fill(0x808080ff)
for i,p in enumerate(ps):
    x,y=i%cols*w,i//cols*h; p.composite(o,x,y,w,p.get_height(),x,y,1,1,2,255)
o.savev(out,'png',[],[])
