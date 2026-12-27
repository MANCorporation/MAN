#!/usr/bin/env python3
"""png.py IN.rgba SIZE OUT.png [SMALLER]: a PNG from the renderer's pixels, smaller by averaging (alpha aware)."""
import sys, zlib, struct, pathlib
src, n, out = sys.argv[1], int(sys.argv[2]), sys.argv[3]
m = int(sys.argv[4]) if len(sys.argv) > 4 else n
px = pathlib.Path(src).read_bytes()
def png(w, h, rows):
    c = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    return b'\x89PNG\r\n\x1a\n' + c(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 6, 0, 0, 0)) + c(b'IDAT', zlib.compress(b''.join(rows), 9)) + c(b'IEND', b'')
def spans():
    for i in range(m):
        a, b = i * n / m, (i + 1) * n / m
        yield [(k, min(b, k + 1) - max(a, k)) for k in range(int(a), min(n, int(b - 1e-9) + 1))]
S = list(spans()); rows = []
if m == n: rows = [b'\0' + px[y * n * 4:(y + 1) * n * 4] for y in range(n)]
else:
    for ys in S:
        row = bytearray(b'\0')
        for xs in S:
            r = g = b = al = w = 0
            for y, wy in ys:
                for x, wx in xs:
                    o = (y * n + x) * 4; k = wy * wx; a = px[o + 3] * k
                    r += px[o] * a; g += px[o + 1] * a; b += px[o + 2] * a; al += a; w += k
            row += bytes([round(r / al), round(g / al), round(b / al), round(al / w)] if al else [0, 0, 0, 0])
        rows.append(bytes(row))
def best(rows):
    last = bytes(m * 4)
    for r in rows:
        r = r[1:]; left = bytes(4) + r[:-4]; ul = bytes(4) + last[:-4]
        def paeth(a, b, c):
            p = a + b - c; x, y, z = abs(p - a), abs(p - b), abs(p - c)
            return a if x <= y and x <= z else b if y <= z else c
        tries = [r, bytes((a - b) & 255 for a, b in zip(r, left)), bytes((a - b) & 255 for a, b in zip(r, last)), bytes((x - (a + b) // 2) & 255 for x, a, b in zip(r, left, last)), bytes((x - paeth(a, b, c)) & 255 for x, a, b, c in zip(r, left, last, ul))]
        i = min(range(5), key=lambda i: sum(min(x, 256 - x) for x in tries[i])); last = r
        yield bytes([i]) + tries[i]
pathlib.Path(out).write_bytes(png(m, m, best(rows)))
