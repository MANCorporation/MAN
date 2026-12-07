# make_trailer_lib.py — drawing helpers and sources for make-trailer.py / trailer_cut.py.
import math, os, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cairo
import gi
gi.require_version('Pango', '1.0')
gi.require_version('PangoCairo', '1.0')
import trailer_plan as P

HERE = os.path.dirname(os.path.abspath(__file__))
R = os.path.dirname(os.path.dirname(HERE))
V = f'{R}/video/trailer'
PREVIEW = '--preview' in sys.argv or os.environ.get('TRAILER_PREVIEW') == '1'
FPS = 30
OW, OH = (960, 540) if PREVIEW else (1920, 1080)
K = OW / 1920

# Adwaita Sans (MAN's UI font) from video/trailer/fonts, via a private fontconfig
conf = f'{V}/fonts/fonts.conf'
open(conf, 'w').write(f'<?xml version="1.0"?><!DOCTYPE fontconfig SYSTEM "fonts.dtd"><fontconfig>'
                      f'<dir>{V}/fonts</dir><include ignore_missing="yes">/etc/fonts/fonts.conf</include>'
                      f'<cachedir>{V}/fonts/cache</cachedir></fontconfig>')
os.environ['FONTCONFIG_FILE'] = conf
from gi.repository import Pango, PangoCairo  # noqa: E402  (after FONTCONFIG_FILE)

NAVY = (0.055, 0.086, 0.157)
GREEN = (0.15, 0.90, 0.47)
BLUE = (0.21, 0.52, 0.89)


def clamp(x, a=0.0, b=1.0):
    return max(a, min(b, x))


def ease(x):          # smooth in-out
    x = clamp(x)
    return x * x * (3 - 2 * x)


def ease_out(x):      # fast start, gentle stop
    x = clamp(x)
    return 1 - (1 - x) ** 3


def lerp(a, b, x):
    return a + (b - a) * x


# ── sources ──
class Frames:
    """Sequential frames of a source at 30 fps, as cairo surfaces (1920x1080)."""
    def __init__(self, kind, name, start):
        self.kind, self.name, self.i = kind, name, 0
        if kind == 'take':
            F = float(open(f'{V}/takes/{name}/slow.txt').read())
            self.p = subprocess.Popen(
                ['ffmpeg', '-v', 'error', '-ss', f'{start * F:.3f}', '-i', f'{V}/takes/{name}/take.mp4',
                 '-vf', f'setpts=(PTS-STARTPTS)/{F},fps={FPS},scale=1920:1080', '-f', 'rawvideo', '-pix_fmt', 'bgra', '-'],
                stdout=subprocess.PIPE)
            self.last = None
        else:
            self.first = int(round(start * FPS)) + 1
            self.held = None

    def next(self):
        if self.kind == 'take':
            data = self.p.stdout.read(1920 * 1080 * 4)
            if len(data) == 1920 * 1080 * 4:
                self.last = cairo.ImageSurface.create_for_data(bytearray(data), cairo.FORMAT_ARGB32, 1920, 1080)
            return self.last
        n = self.first + self.i
        self.i += 1
        # final renders in laptop/<shot>, drafts in laptop/draft/<shot>
        for d in (f'{V}/laptop/{self.name}', f'{V}/laptop/draft/{self.name}'):
            p = f'{d}/{n:04}.png'
            if os.path.exists(p):
                self.held = cairo.ImageSurface.create_from_png(p)
                break
        return self.held   # the last frame again when the shot is shorter than its slot

    def close(self):
        if self.kind == 'take':
            self.p.kill()


def draw_source(cr, surf, zoom=1.0, cx=960, cy=540):
    """Draw a source frame filling the output, zoomed by 'zoom' around (cx, cy) (source pixels)."""
    if surf is None:
        return
    sw = surf.get_width()
    s = OW / sw * zoom
    # keep the view inside the picture (no black edges when zoomed)
    hw, hh = 960 / zoom, 540 / zoom
    cx, cy = min(max(cx, hw), 1920 - hw), min(max(cy, hh), 1080 - hh)
    cr.save()
    cr.translate(OW / 2, OH / 2)
    cr.scale(s, s)
    cr.translate(-cx * sw / 1920, -cy * sw / 1920)
    cr.set_source_surface(surf, 0, 0)
    cr.get_source().set_filter(cairo.FILTER_GOOD)
    cr.paint()
    cr.restore()


def text(cr, msg, size, y, alpha=1.0, weight=600, color=(1, 1, 1), spacing=0.0, x=None, align='center'):
    lay = PangoCairo.create_layout(cr)
    fd = Pango.FontDescription(f'Adwaita Sans {size * K:.1f}px')
    fd.set_weight(weight)
    lay.set_font_description(fd)
    attrs = Pango.AttrList()
    if spacing:
        attrs.insert(Pango.attr_letter_spacing_new(int(spacing * K * Pango.SCALE)))
    lay.set_attributes(attrs)
    lay.set_text(msg, -1)
    w, h = lay.get_pixel_size()
    px = (OW - w) / 2 if x is None else x * K - (w / 2 if align == 'center' else 0)
    cr.move_to(px, y * K - h / 2)
    cr.set_source_rgba(*color, alpha)
    PangoCairo.show_layout(cr, lay)
    return w / K


def vignette(cr, strength=0.45):
    g = cairo.RadialGradient(OW / 2, OH / 2, OH * 0.35, OW / 2, OH / 2, OW * 0.75)
    g.add_color_stop_rgba(0, 0, 0, 0, 0)
    g.add_color_stop_rgba(1, 0, 0, 0, strength)
    cr.set_source(g)
    cr.paint()


def logo(cr, x, y, h, alpha=1.0, draw=1.0, glow=0.0):
    """The MAN arch (logo v2), h tall, centred at (x, y); 'draw' 0..1 traces it in."""
    s = h / 270 * K
    cr.save()
    cr.translate(x * K, y * K)
    cr.scale(s, s)
    # arch outline as a thick stroked path: left leg up, across, right leg down
    path = [(-131, 135), (-73, -100), (73, -100), (131, 135)]
    seg = [math.dist(path[i], path[i + 1]) for i in range(3)]
    total = sum(seg) * clamp(draw)
    cr.move_to(*path[0])
    for i in range(3):
        if total <= 0:
            break
        f = min(1, total / seg[i])
        cr.line_to(lerp(path[i][0], path[i + 1][0], f), lerp(path[i][1], path[i + 1][1], f))
        total -= seg[i]
    cr.set_line_width(58)
    cr.set_line_join(cairo.LINE_JOIN_MITER)
    cr.set_line_cap(cairo.LINE_CAP_BUTT)
    if glow:
        for wdt, a in ((110, 0.05), (85, 0.08), (70, 0.12)):
            cr.set_line_width(wdt)
            cr.set_source_rgba(*GREEN, a * glow * alpha)
            cr.stroke_preserve()
        cr.set_line_width(58)
    cr.set_source_rgba(*GREEN, alpha)
    cr.stroke()
    cr.restore()


