#!/usr/bin/env python3
"""png.py IN.png OUT.png SIZE: a smaller copy, by averaging with the transparency in mind."""
import sys, gi; gi.require_version('GdkPixbuf', '2.0')
from gi.repository import GdkPixbuf, GLib
b = GdkPixbuf.Pixbuf.new_from_file(sys.argv[1]); n, st, px, m = b.get_width(), b.get_rowstride(), b.get_pixels(), int(sys.argv[3])
assert b.get_has_alpha() and b.get_height() == n
def spans():
    for i in range(m):
        a, e = i * n / m, (i + 1) * n / m
        yield [(k, min(e, k + 1) - max(a, k)) for k in range(int(a), min(n, int(e - 1e-9) + 1))]
S = list(spans()); out = bytearray()
for ys in S:
    for xs in S:
        r = g = bl = al = w = 0
        for y, wy in ys:
            for x, wx in xs:
                o = y * st + x * 4; k = wy * wx; a = px[o + 3] * k
                r += px[o] * a; g += px[o + 1] * a; bl += px[o + 2] * a; al += a; w += k
        out += bytes([round(r / al), round(g / al), round(bl / al), round(al / w)] if al else [0, 0, 0, 0])
GdkPixbuf.Pixbuf.new_from_bytes(GLib.Bytes.new(bytes(out)), GdkPixbuf.Colorspace.RGB, True, 8, m, m, m * 4).savev(sys.argv[2], 'png', ['compression'], ['9'])
