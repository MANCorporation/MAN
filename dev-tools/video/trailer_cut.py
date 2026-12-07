# The MAN trailer's cut: what is on screen when, used by make-trailer.py.
# Times in bars (trailer_plan: 1 bar = 2 s at 120 BPM). Take start times
# ('ss') are in final-video seconds of each take (see takes/NAME/sheet.jpg).
import math
import cairo
from make_trailer_lib import (Frames, clamp, ease, ease_out, lerp, draw_source, text, vignette, logo,
                              K, OW, OH, GREEN, BLUE, NAVY)
import trailer_plan as P

T = P.t
CUT = []


def shot(a, b, kind, src, ss=0.0, cam0=(1.0, 960, 540), cam1=None, caption=None, cap_at=0.25, ease_cam=ease):
    """A piece of a source from bar a to bar b, camera (zoom, cx, cy) moving cam0 -> cam1."""
    cam1 = cam1 or cam0
    key = f'{src}@{a}'

    def draw(cr, c, t, srcs):
        if key not in srcs:
            srcs[key] = Frames(kind, src, ss)
        x = ease_cam((t - c['a']) / (c['b'] - c['a']))
        z, cx, cy = (lerp(cam0[i], cam1[i], x) for i in range(3))
        draw_source(cr, srcs[key].next(), z, cx, cy)
        if kind == 'take':
            vignette(cr, 0.35)
        if caption:
            u = t - c['a'] - cap_at
            out = c['b'] - t
            if u > 0:
                a_ = clamp(u / 0.35) * clamp(out / 0.25)
                dy = 24 * (1 - ease_out(u / 0.5))
                # soft dark band behind the words so they read on any footage
                g = cairo.LinearGradient(0, OH * 0.76, 0, OH)
                g.add_color_stop_rgba(0, 0, 0, 0, 0)
                g.add_color_stop_rgba(1, 0, 0, 0, 0.75 * a_)
                cr.set_source(g)
                cr.paint()
                text(cr, caption, 60, 985 + dy, a_, weight=700, spacing=-1)
    CUT.append({'a': T(a), 'b': T(b), 'key': key, 'kind': kind, 'src': src, 'draw': draw})


def flash(at, dur=0.3, strength=0.85):
    def draw(cr, c, t, srcs):
        x = (t - c['a']) / dur
        cr.set_source_rgba(1, 1, 1, strength * (1 - x) ** 2)
        cr.paint()
    CUT.append({'a': T(at), 'b': T(at) + dur, 'draw': draw})


def fade(a, b, to_black=True):
    def draw(cr, c, t, srcs):
        x = (t - c['a']) / (c['b'] - c['a'])
        cr.set_source_rgba(0, 0, 0, x if to_black else 1 - x)
        cr.paint()
    CUT.append({'a': T(a), 'b': T(b), 'draw': draw})


def end_card(a, b):
    def draw(cr, c, t, srcs):
        u = t - c['a']
        # deep navy floor glow, rising
        gy = lerp(OH * 1.25, OH * 1.02, ease_out((u - 3.0) / 2.0))
        ga = clamp((u - 3.0) / 1.5)
        g = cairo.RadialGradient(OW / 2, gy, 0, OW / 2, gy, OW * 0.42)
        g.add_color_stop_rgba(0, 0.35, 0.55, 0.95, 0.75 * ga)
        g.add_color_stop_rgba(0.45, 0.12, 0.22, 0.55, 0.35 * ga)
        g.add_color_stop_rgba(1, 0, 0, 0, 0)
        cr.set_source(g)
        cr.paint()
        # the arch draws itself in, then settles with a glow
        lift = 40 * (1 - ease_out((u - 0.1) / 1.4))
        logo(cr, 960, 420 + lift, 170, alpha=clamp(u / 0.2), draw=ease_out(u / 0.8),
             glow=clamp((u - 0.6) / 0.6) * (0.6 + 0.4 * math.sin(u * 1.7) ** 2))
        a1 = clamp((u - 0.9) / 0.6)
        text(cr, 'MAN', 92, 600 + 14 * (1 - ease_out((u - 0.9) / 0.8)), a1, weight=800, spacing=22)
        a2 = clamp((u - 1.9) / 0.6)
        text(cr, 'Simple to use. Lovely to look at.', 36, 680, a2 * 0.85, weight=500)
        a3 = clamp((u - 3.4) / 0.7)
        text(cr, 'MORE ON', 20, 868, a3 * 0.75, weight=600, spacing=6)
        text(cr, 'mancorporation.com', 44, 912, a3, weight=700)
        a4 = clamp((u - 4.4) / 0.8)
        text(cr, 'MAN 10 is a TEST version: try it, and keep a copy of your important files.',
             20, 1030, a4 * 0.7, weight=500)
    CUT.append({'a': T(a), 'b': T(b), 'draw': draw})


# ── Act 1: the laptop (bars 0-8) ──
shot(0, 2, 'laptop', 's1')
shot(2, 4, 'laptop', 's2')
shot(4, 6, 'laptop', 's3')
shot(6, 8, 'laptop', 's4')           # ends on the screen, full frame = the bar take at ss

# ── Act 2: MAN up close (bars 8-24) ──
shot(8, 9.5, 'take', 'bar', 1.0, (1.0, 960, 540), (2.3, 330, 960), 'This is MAN.', cap_at=0.6)
shot(9.5, 11, 'take', 'launcher', 1.8, (1.2, 960, 520), (1.45, 940, 470), 'Every app, one click away.')
shot(11, 12, 'take', 'launcher', 4.6, (1.45, 940, 470), (1.3, 1100, 560))
shot(12, 13.5, 'take', 'quick', 1.4, (1.9, 1600, 860), (2.3, 1700, 880), 'Sound, network and Focus, right here.')
shot(13.5, 15, 'take', 'files', 0.8, (1.3, 960, 500), (1.5, 980, 520), 'Your files, neat and tidy.')
shot(15, 16, 'take', 'notify', 1.2, (2.3, 1700, 160), (2.7, 1720, 120))
flash(16)
shot(16, 17.5, 'take', 'lock', 2.7, (1.35, 960, 560), (1.6, 960, 600), 'Welcome back.', cap_at=1.6)
shot(17.5, 18.5, 'take', 'editor', 1.6, (2.4, 900, 430), (2.7, 950, 430))
shot(18.5, 20, 'take', 'settings', 0.8, (1.3, 960, 500), (1.4, 980, 520), 'Make it yours.')
shot(20, 21, 'take', 'calc', 0.8, (1.6, 960, 540), (1.8, 960, 540))
shot(21, 22.5, 'take', 'software', 1.4, (1.3, 960, 540), (1.4, 960, 520), 'Apps for everything, from Flathub.')
shot(22.5, 24, 'take', 'files', 3.2, (1.4, 960, 540), (1.0, 960, 540))   # ends full frame = s5 start

# ── Act 3: back out to the laptop, then the logo (bars 24-32) ──
shot(24, 26, 'laptop', 's5')
flash(26, 0.4, 0.6)
end_card(26, 32)
fade(31.4, 32)
