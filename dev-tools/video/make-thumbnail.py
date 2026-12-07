#!/usr/bin/env python3
"""make-thumbnail.py [LAPTOP.png] — YouTube thumbnail for the MAN trailer.

Writes video/MAN-trailer-thumbnail.png (1920x1080) and .jpg (under 2 MB, YouTube's limit).
The laptop is a full-quality Blender frame of the trailer (default: shot s4, frame 1).
"""
import math, os, random, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cairo
import make_trailer_lib as L
from gi.repository import Pango, PangoCairo

W, H = 1920, 1080
src = sys.argv[1] if len(sys.argv) > 1 else f'{L.V}/laptop/s4/0001.png'
out = f'{L.R}/video/MAN-trailer-thumbnail'

s = cairo.ImageSurface(cairo.FORMAT_ARGB32, W, H)
cr = cairo.Context(s)

# background: deep navy, brighter behind the laptop
cr.set_source_rgb(0.012, 0.02, 0.045)
cr.paint()
g = cairo.RadialGradient(1380, 470, 60, 1380, 470, 1100)
g.add_color_stop_rgba(0, 0.10, 0.20, 0.42, 0.95)
g.add_color_stop_rgba(0.45, 0.04, 0.08, 0.20, 0.7)
g.add_color_stop_rgba(1, 0, 0, 0, 0)
cr.set_source(g)
cr.paint()
# green glow low on the left, under the words
g = cairo.RadialGradient(420, 820, 20, 420, 820, 760)
g.add_color_stop_rgba(0, *L.GREEN, 0.22)
g.add_color_stop_rgba(1, *L.GREEN, 0)
cr.set_source(g)
cr.paint()
# faint stars
rnd = random.Random(7)
for _ in range(260):
    x, y, r = rnd.uniform(0, W), rnd.uniform(0, H), rnd.uniform(0.6, 1.8)
    cr.arc(x, y, r, 0, 2 * math.pi)
    cr.set_source_rgba(0.8, 0.88, 1, rnd.uniform(0.12, 0.45))
    cr.fill()

# the laptop, light-added onto the background (its render background is black)
lap = cairo.ImageSurface.create_from_png(src)
sc = 0.93
cr.save()
cr.translate(500, 40)
cr.scale(sc * W / lap.get_width(), sc * W / lap.get_width())
cr.set_source_surface(lap, 0, 0)
cr.set_operator(cairo.OPERATOR_SCREEN)
cr.paint()
cr.restore()
# fade the bottom edge of the render into the background
g = cairo.LinearGradient(0, 900, 0, 1080)
g.add_color_stop_rgba(0, 0.012, 0.02, 0.045, 0)
g.add_color_stop_rgba(1, 0.012, 0.02, 0.045, 1)
cr.set_source(g)
cr.paint()
# darken the far left so the words stay clear
g = cairo.LinearGradient(0, 0, 1150, 0)
g.add_color_stop_rgba(0, 0.012, 0.02, 0.045, 0.85)
g.add_color_stop_rgba(0.55, 0.012, 0.02, 0.045, 0.55)
g.add_color_stop_rgba(1, 0.012, 0.02, 0.045, 0)
cr.set_source(g)
cr.paint()


def words(msg, size, x, y, weight=900, color=(1, 1, 1), spacing=0, glow=None, outline=0):
    lay = PangoCairo.create_layout(cr)
    fd = Pango.FontDescription(f'Adwaita Sans {size}px')
    fd.set_weight(weight)
    lay.set_font_description(fd)
    if spacing:
        a = Pango.AttrList()
        a.insert(Pango.attr_letter_spacing_new(int(spacing * Pango.SCALE)))
        lay.set_attributes(a)
    lay.set_text(msg, -1)
    w, h = lay.get_pixel_size()
    cr.move_to(x, y)
    PangoCairo.layout_path(cr, lay)
    if glow:
        for i in range(24):
            lw, a = 70 * (1 - i / 24) + 4, 0.022
            cr.set_line_width(lw)
            cr.set_line_join(cairo.LINE_JOIN_ROUND)
            cr.set_source_rgba(*glow, a)
            cr.stroke_preserve()
    if outline:
        cr.set_line_width(outline)
        cr.set_line_join(cairo.LINE_JOIN_ROUND)
        cr.set_source_rgba(0, 0, 0, 0.55)
        cr.stroke_preserve()
    cr.set_source_rgb(*color)
    cr.fill()
    return w, h


# logo + words
L.logo(cr, 205, 215, 150, glow=1.4)
words('MEET', 150, 92, 320, color=(1, 1, 1), spacing=6, outline=10)
words('MAN', 300, 80, 440, color=L.GREEN, spacing=10, glow=L.GREEN)

# pill: "New desktop" style tag
lay_txt = 'Your computer, simple again.'
lay = PangoCairo.create_layout(cr)
fd = Pango.FontDescription('Adwaita Sans 52px')
fd.set_weight(700)
lay.set_font_description(fd)
lay.set_text(lay_txt, -1)
tw, th = lay.get_pixel_size()
px, py, pw, ph = 92, 820, tw + 72, th + 34
r = ph / 2
cr.new_sub_path()
cr.arc(px + pw - r, py + r, r, -math.pi / 2, math.pi / 2)
cr.arc(px + r, py + r, r, math.pi / 2, 3 * math.pi / 2)
cr.close_path()
cr.set_source_rgba(1, 1, 1, 0.12)
cr.fill_preserve()
cr.set_line_width(2.5)
cr.set_source_rgba(1, 1, 1, 0.35)
cr.stroke()
cr.move_to(px + 36, py + 17)
cr.set_source_rgb(1, 1, 1)
PangoCairo.show_layout(cr, lay)

# soft vignette
g = cairo.RadialGradient(W / 2, H / 2, H * 0.45, W / 2, H / 2, W * 0.72)
g.add_color_stop_rgba(0, 0, 0, 0, 0)
g.add_color_stop_rgba(1, 0, 0, 0, 0.5)
cr.set_source(g)
cr.paint()

s.write_to_png(out + '.png')
ff = os.environ.get('FFMPEG', f'{L.R}/tools/ffmpeg/ffmpeg')
if not os.path.exists(ff):
    ff = 'ffmpeg'
for q in (2, 3, 4, 5, 6):
    subprocess.run([ff, '-v', 'error', '-y', '-i', out + '.png', '-q:v', str(q), out + '.jpg'], check=True)
    if os.path.getsize(out + '.jpg') < 2_000_000:
        break
print(out + '.jpg', os.path.getsize(out + '.jpg'))
