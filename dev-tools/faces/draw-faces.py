#!/usr/bin/env python3
"""Draws MAN's own profile pictures (512x512 PNG) into OUTDIR.
Usage: draw-faces.py OUTDIR   (needs pycairo)"""
import cairo, math, random, sys, os

S = 512
out = sys.argv[1]

def grad(ctx, stops, x0=0, y0=0, x1=0, y1=S):
    g = cairo.LinearGradient(x0, y0, x1, y1)
    for off, col in stops:
        g.add_color_stop_rgba(off, *rgb(col))
    return g

def rgb(h, a=1.0):
    h = h.lstrip('#')
    return (int(h[0:2], 16) / 255, int(h[2:4], 16) / 255, int(h[4:6], 16) / 255, a)

def surface():
    s = cairo.ImageSurface(cairo.FORMAT_ARGB32, S, S)
    return s, cairo.Context(s)

def mountains():
    s, c = surface()
    c.set_source(grad(c, [(0, '#2b1a5c'), (0.45, '#c2417a'), (0.8, '#ff9a4d'), (1, '#ffd27a')]))
    c.paint()
    # Sun
    sun = cairo.RadialGradient(256, 300, 10, 256, 300, 120)
    sun.add_color_stop_rgba(0, *rgb('#fff4c2'))
    sun.add_color_stop_rgba(0.55, *rgb('#ffd36b'))
    sun.add_color_stop_rgba(1, *rgb('#ffd36b', 0))
    c.set_source(sun)
    c.arc(256, 300, 120, 0, 2 * math.pi)
    c.fill()
    c.set_source_rgba(*rgb('#fff1b8'))
    c.arc(256, 300, 62, 0, 2 * math.pi)
    c.fill()
    layers = [
        ('#7a2e6b', [(0, 360), (90, 250), (170, 320), (250, 210), (340, 300), (420, 240), (512, 330)]),
        ('#4a1f5a', [(0, 410), (70, 330), (150, 390), (240, 300), (330, 380), (430, 310), (512, 380)]),
        ('#24123d', [(0, 470), (110, 390), (210, 450), (300, 380), (400, 450), (512, 400)]),
    ]
    for col, pts in layers:
        c.move_to(0, S)
        for x, y in pts:
            c.line_to(x, y)
        c.line_to(S, S)
        c.close_path()
        c.set_source_rgba(*rgb(col))
        c.fill()
    return s

def ocean():
    s, c = surface()
    c.set_source(grad(c, [(0, '#8fd8ff'), (0.5, '#3aa0e8'), (1, '#0b3d91')]))
    c.paint()
    for i, (y, col, amp) in enumerate([(250, '#5fb8f2', 18), (310, '#2f8fdc', 22), (370, '#1c6fc4', 24), (430, '#0f4fa0', 26)]):
        c.move_to(0, S)
        c.line_to(0, y)
        for x in range(0, S + 8, 8):
            c.line_to(x, y + amp * math.sin(x / 512 * 2 * math.pi * 2 + i * 1.3))
        c.line_to(S, S)
        c.close_path()
        c.set_source_rgba(*rgb(col))
        c.fill_preserve()
        c.new_path()
        # foam line
        c.set_line_width(5)
        c.set_source_rgba(1, 1, 1, 0.35)
        c.move_to(0, y)
        for x in range(0, S + 8, 8):
            c.line_to(x, y + amp * math.sin(x / 512 * 2 * math.pi * 2 + i * 1.3))
        c.stroke()
    # Sun + gulls
    c.set_source_rgba(1, 1, 0.9, 0.95)
    c.arc(380, 120, 44, 0, 2 * math.pi)
    c.fill()
    c.set_source_rgba(1, 1, 1, 0.9)
    c.set_line_width(6)
    c.set_line_cap(cairo.LINE_CAP_ROUND)
    for (x, y, w) in [(140, 120, 34), (200, 160, 24)]:
        c.move_to(x - w, y)
        c.curve_to(x - w / 2, y - w / 2, x - 6, y - w / 3, x, y)
        c.curve_to(x + 6, y - w / 3, x + w / 2, y - w / 2, x + w, y)
        c.stroke()
    return s

def space():
    s, c = surface()
    bg = cairo.RadialGradient(180, 160, 20, 256, 256, 420)
    bg.add_color_stop_rgba(0, *rgb('#3b2d8f'))
    bg.add_color_stop_rgba(0.6, *rgb('#141a4a'))
    bg.add_color_stop_rgba(1, *rgb('#070a1f'))
    c.set_source(bg)
    c.paint()
    rnd = random.Random(7)
    for _ in range(110):
        x, y, r = rnd.uniform(0, S), rnd.uniform(0, S), rnd.choice([1, 1, 1.5, 2, 2.5])
        c.set_source_rgba(1, 1, 1, rnd.uniform(0.4, 1))
        c.arc(x, y, r, 0, 2 * math.pi)
        c.fill()
    # Planet with ring
    cx, cy, R = 256, 270, 120
    def ring(front):
        c.save()
        c.translate(cx, cy)
        c.rotate(-0.35)
        c.scale(1, 0.28)
        c.set_line_width(44)
        c.set_source_rgba(*rgb('#ffd59e', 1))
        if front:
            c.arc(0, 0, R * 1.65, 0, math.pi)
        else:
            c.arc(0, 0, R * 1.65, math.pi, 2 * math.pi)
        c.stroke()
        c.restore()
    ring(False)
    pg = cairo.LinearGradient(cx - R, cy - R, cx + R, cy + R)
    pg.add_color_stop_rgba(0, *rgb('#ffb86b'))
    pg.add_color_stop_rgba(0.5, *rgb('#e8566c'))
    pg.add_color_stop_rgba(1, *rgb('#7b2a8f'))
    c.set_source(pg)
    c.arc(cx, cy, R, 0, 2 * math.pi)
    c.fill()
    c.save()
    c.arc(cx, cy, R, 0, 2 * math.pi)
    c.clip()
    c.set_source_rgba(1, 1, 1, 0.12)
    for dy in (-60, -10, 45):
        c.rectangle(cx - R, cy + dy, 2 * R, 18)
    c.fill()
    c.restore()
    ring(True)
    # A small moon
    c.set_source_rgba(*rgb('#e9ecff'))
    c.arc(410, 110, 26, 0, 2 * math.pi)
    c.fill()
    return s

def flower():
    s, c = surface()
    c.set_source(grad(c, [(0, '#c9f7b0'), (1, '#3fae6b')]))
    c.paint()
    # leaves
    c.set_source_rgba(*rgb('#2c8a52'))
    for ang in (-0.9, 0.9):
        c.save()
        c.translate(256, 420)
        c.rotate(ang)
        c.scale(1, 0.42)
        c.arc(0, -160, 110, 0, 2 * math.pi)
        c.restore()
        c.fill()
    c.set_source_rgba(*rgb('#2c8a52'))
    c.set_line_width(16)
    c.move_to(256, 512)
    c.curve_to(250, 420, 262, 340, 256, 256)
    c.stroke()
    # petals
    for i in range(8):
        a = i * math.pi / 4
        c.save()
        c.translate(256, 220)
        c.rotate(a)
        c.scale(1, 0.55)
        pg = cairo.RadialGradient(0, -90, 10, 0, -90, 95)
        pg.add_color_stop_rgba(0, *rgb('#ffe3f1'))
        pg.add_color_stop_rgba(1, *rgb('#ff5fa2'))
        c.set_source(pg)
        c.arc(0, -90, 88, 0, 2 * math.pi)
        c.fill()
        c.restore()
    cg = cairo.RadialGradient(246, 210, 5, 256, 220, 56)
    cg.add_color_stop_rgba(0, *rgb('#fff3a6'))
    cg.add_color_stop_rgba(1, *rgb('#f5a300'))
    c.set_source(cg)
    c.arc(256, 220, 56, 0, 2 * math.pi)
    c.fill()
    return s

for name, fn in [('man-mountains', mountains), ('man-ocean', ocean), ('man-space', space), ('man-flower', flower)]:
    fn().write_to_png(os.path.join(out, name + '.png'))
    print(name)
