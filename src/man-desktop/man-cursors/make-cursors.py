#!/usr/bin/env python3
"""MAN Cursors: MAN's own mouse pointers, drawn here with cairo.

    make-cursors.py THEME_DIR            the cursor theme (index.theme + cursors/)
    make-cursors.py --sheet OUT.png      every cursor on one picture, to look at
    make-cursors.py --png NAME SIZE OUT  one cursor as a picture (the videos use it)

The look: white shapes with rounded corners, a MAN navy outline and a soft
shadow. The arrow is a dart without a stem. Busy is a ring with a turning MAN
blue arc. Each cursor is drawn on a 24-unit grid and written at 24, 32, 48,
64 and 96 pixels in the Xcursor format, which GNOME, GTK and Qt all read.
"""
import json
import math
import os
import struct
import sys

import cairo

NAVY = (0.055, 0.086, 0.157)       # #0e1628, the MAN navy of the bar and windows
WHITE = (1, 1, 1)
BLUE = (0.208, 0.518, 0.894)       # #3584e4, MAN blue
RED = (0.878, 0.106, 0.141)
SIZES = (24, 32, 48, 64, 96)
OUTLINE = 1.15                      # in grid units, outside the white shape
GRID = 24.0


# ---- shapes (grid units, 24 x 24) ----

def rounded_poly(cr, pts, r):
    """A closed polygon with rounded corners of radius r."""
    n = len(pts)
    for i in range(n):
        p0, p1, p2 = pts[i - 1], pts[i], pts[(i + 1) % n]
        v1 = (p0[0] - p1[0], p0[1] - p1[1])
        v2 = (p2[0] - p1[0], p2[1] - p1[1])
        l1, l2 = math.hypot(*v1), math.hypot(*v2)
        rr = min(r, l1 / 2.2, l2 / 2.2)
        a = (p1[0] + v1[0] / l1 * rr, p1[1] + v1[1] / l1 * rr)
        b = (p1[0] + v2[0] / l2 * rr, p1[1] + v2[1] / l2 * rr)
        if i == 0:
            cr.move_to(*a)
        else:
            cr.line_to(*a)
        cr.curve_to(p1[0], p1[1], p1[0], p1[1], *b)
    cr.close_path()


def rrect(cr, x, y, w, h, r):
    r = min(r, w / 2, h / 2)
    cr.new_sub_path()
    cr.arc(x + w - r, y + r, r, -math.pi / 2, 0)
    cr.arc(x + w - r, y + h - r, r, 0, math.pi / 2)
    cr.arc(x + r, y + h - r, r, math.pi / 2, math.pi)
    cr.arc(x + r, y + r, r, math.pi, 3 * math.pi / 2)
    cr.close_path()


DART = [(3.0, 2.6), (19.0, 12.2), (11.3, 13.4), (7.4, 20.6)]


def dart(cr, dx=0, dy=0, k=1.0):
    rounded_poly(cr, [(dx + x * k, dy + y * k) for x, y in DART], 1.5 * k)


def tri(cr, cx, cy, ang, size):
    """A rounded triangle pointing along ang (radians), centred on its base middle."""
    pts = []
    for a, d in ((0, size), (2.35, size * 0.78), (-2.35, size * 0.78)):
        pts.append((cx + math.cos(ang + a) * d, cy + math.sin(ang + a) * d))
    rounded_poly(cr, pts, size * 0.22)


def double_arrow(cr, ang, gap=3.0, size=4.4, cx=12, cy=12, bar=False):
    for s in (1, -1):
        a = ang if s == 1 else ang + math.pi
        tri(cr, cx + math.cos(a) * (gap + size * 0.4), cy + math.sin(a) * (gap + size * 0.4), a, size)
    if bar:
        w, h = (2.0, 13.0) if abs(math.cos(ang)) > 0.5 else (13.0, 2.0)
        rrect(cr, cx - w / 2, cy - h / 2, w, h, 0.8)


def hand(cr, grab=False):
    if not grab:
        rrect(cr, 8.2, 1.8, 4.2, 12.5, 2.1)            # index finger
    for x, top in ((12.0, 8.6), (15.3, 9.4), (18.2, 10.6)):
        rrect(cr, x - (0.4 if grab else 0), top if not grab else 8.8, 3.6, 6.0, 1.8)
    if grab:
        rrect(cr, 8.4, 8.6, 3.6, 6.2, 1.8)
    rrect(cr, 7.4, 10.4, 14.4, 10.8, 4.4)            # palm
    rounded_poly(cr, [(3.4, 12.6), (6.0, 11.2), (9.6, 15.2), (8.6, 19.4)], 1.8)  # thumb


def ibeam(cr, vertical=False):
    def seg(x0, y0, x1, y1):
        cr.move_to(x0, y0); cr.line_to(x1, y1)
    if vertical:
        seg(5, 12, 19, 12); seg(5, 8.6, 5, 15.4); seg(19, 8.6, 19, 15.4)
        cr.move_to(3.4, 8.6); cr.curve_to(4.4, 8.6, 5, 9.2, 5, 10.4)
    else:
        seg(12, 4.5, 12, 19.5)
        seg(9.0, 4.0, 15.0, 4.0); seg(9.0, 20.0, 15.0, 20.0)


def plus(cr, cx, cy, r, w):
    rrect(cr, cx - w / 2, cy - r, w, 2 * r, w / 2)
    rrect(cr, cx - r, cy - w / 2, 2 * r, w, w / 2)


# ---- drawing with outline and shadow ----

def paint(cr, shape, fill=WHITE, stroke_paths=False, width=2.2):
    """shape(cr) builds a path. Shadow, navy outline, then the white shape."""
    def path():
        cr.new_path(); shape(cr)
    if stroke_paths:
        cr.set_line_cap(cairo.LINE_CAP_ROUND); cr.set_line_join(cairo.LINE_JOIN_ROUND)
        for i, (w, a) in enumerate(((width + 2 * OUTLINE + 2.4, 0.06), (width + 2 * OUTLINE + 1.2, 0.10))):
            cr.save(); cr.translate(0, 0.7); path(); cr.set_source_rgba(0, 0, 0, a); cr.set_line_width(w); cr.stroke(); cr.restore()
        path(); cr.set_source_rgb(*NAVY); cr.set_line_width(width + 2 * OUTLINE); cr.stroke()
        path(); cr.set_source_rgb(*fill); cr.set_line_width(width); cr.stroke()
        return
    cr.set_line_join(cairo.LINE_JOIN_ROUND)
    for w, a in ((2 * OUTLINE + 2.6, 0.05), (2 * OUTLINE + 1.6, 0.08), (2 * OUTLINE + 0.6, 0.12)):
        cr.save(); cr.translate(0, 0.8); path(); cr.set_source_rgba(0, 0, 0, a)
        cr.set_line_width(w); cr.stroke_preserve(); cr.fill(); cr.restore()
    path(); cr.set_source_rgb(*NAVY); cr.set_line_width(2 * OUTLINE); cr.stroke_preserve(); cr.fill()
    path(); cr.set_source_rgb(*fill); cr.fill()


def badge(cr, cx, cy, r, inner):
    paint(cr, lambda c: c.arc(cx, cy, r, 0, 2 * math.pi))
    cr.save(); inner(cr); cr.restore()


def navy_line(cr, pts, w=1.3):
    cr.set_source_rgb(*NAVY); cr.set_line_width(w)
    cr.set_line_cap(cairo.LINE_CAP_ROUND); cr.set_line_join(cairo.LINE_JOIN_ROUND)
    cr.move_to(*pts[0])
    for p in pts[1:]:
        cr.line_to(*p)
    cr.stroke()


def spinner(cr, cx, cy, r, phase, w=2.6):
    cr.set_line_cap(cairo.LINE_CAP_ROUND)
    for lw, col, a in ((w + 2 * OUTLINE + 1.4, (0, 0, 0), 0.10), (w + 2 * OUTLINE, NAVY, 1), (w, WHITE, 1)):
        cr.new_path(); cr.arc(cx, cy + (0.6 if a < 1 else 0), r, 0, 2 * math.pi)
        cr.set_source_rgba(*col, a); cr.set_line_width(lw); cr.stroke()
    a0 = phase * 2 * math.pi - math.pi / 2
    cr.new_path(); cr.arc(cx, cy, r, a0, a0 + 2.0)
    cr.set_source_rgb(*BLUE); cr.set_line_width(w * 0.82); cr.stroke()


# Each cursor: (hotspot in grid units, draw(cr, frame), frames)
def c_default(cr, f): paint(cr, dart)


def c_pointer(cr, f): paint(cr, hand)


def c_grab(cr, f): paint(cr, lambda c: hand(c, grab=True))


def c_text(cr, f): paint(cr, ibeam, stroke_paths=True, width=1.9)


def c_vtext(cr, f): paint(cr, lambda c: ibeam(c, True), stroke_paths=True, width=1.9)


def c_wait(cr, f): spinner(cr, 12, 12, 7.2, f / 16)


def c_progress(cr, f):
    paint(cr, lambda c: dart(c, 0, 0, 0.82))
    spinner(cr, 17.6, 17.4, 3.9, f / 16, w=1.9)


def c_help(cr, f):
    paint(cr, lambda c: dart(c, 0, 0, 0.82))
    def q(c):
        c.set_source_rgb(*NAVY); c.select_font_face('Sans', cairo.FONT_SLANT_NORMAL, cairo.FONT_WEIGHT_BOLD)
        c.set_font_size(6.4); e = c.text_extents('?'); c.move_to(17.6 - e.x_advance / 2, 19.7); c.show_text('?')
    badge(cr, 17.6, 17.6, 4.4, q)


def c_context(cr, f):
    paint(cr, lambda c: dart(c, 0, 0, 0.82))
    paint(cr, lambda c: rrect(c, 13.0, 13.4, 9.2, 8.6, 1.6))
    for y in (15.9, 17.8, 19.7):
        navy_line(cr, [(14.9, y), (20.2, y)], 1.0)


def c_copy(cr, f):
    paint(cr, lambda c: dart(c, 0, 0, 0.82))
    badge(cr, 17.6, 17.6, 4.4, lambda c: (plus(c, 17.6, 17.6, 2.5, 1.3), c.set_source_rgb(*NAVY), c.fill()))


def c_alias(cr, f):
    paint(cr, lambda c: dart(c, 0, 0, 0.82))
    def arrow(c):
        navy_line(c, [(15.6, 19.6), (15.6, 17.4), (19.6, 17.4)], 1.2)
        navy_line(c, [(18.2, 15.9), (19.7, 17.4), (18.2, 18.9)], 1.2)
    badge(cr, 17.6, 17.6, 4.4, arrow)


def c_move(cr, f):
    paint(cr, lambda c: [tri(c, 12 + math.cos(a) * 5.0, 12 + math.sin(a) * 5.0, a, 4.0)
                         for a in (0, math.pi / 2, math.pi, -math.pi / 2)])
    paint(cr, lambda c: c.arc(12, 12, 1.7, 0, 2 * math.pi))


def c_crosshair(cr, f): paint(cr, lambda c: plus(c, 12, 12, 8.5, 2.0))


def c_cell(cr, f): paint(cr, lambda c: plus(c, 12, 12, 7.0, 4.0))


def c_not_allowed(cr, f):
    paint(cr, lambda c: (c.arc(12, 12, 8.0, 0, 2 * math.pi), c.new_sub_path(), c.arc_negative(12, 12, 5.0, 2 * math.pi, 0)))
    cr.set_fill_rule(cairo.FILL_RULE_EVEN_ODD)
    cr.new_path(); cr.arc(12, 12, 8.0, 0, 2 * math.pi); cr.arc_negative(12, 12, 5.4, 2 * math.pi, 0)
    cr.set_source_rgb(*RED); cr.fill()
    navy_line(cr, [(8.2, 15.8), (15.8, 8.2)], 4.4)
    cr.set_source_rgb(*RED); cr.set_line_width(2.2); cr.move_to(8.2, 15.8); cr.line_to(15.8, 8.2); cr.stroke()


def c_zoom(sign):
    def draw(cr, f):
        paint(cr, lambda c: (c.arc(10, 10, 6.8, 0, 2 * math.pi)))
        paint(cr, lambda c: rounded_poly(c, [(14.0, 15.6), (15.6, 14.0), (21.2, 19.6), (19.6, 21.2)], 0.9))
        plus(cr, 10, 10, 3.6, 1.6) if sign > 0 else rrect(cr, 6.4, 9.2, 7.2, 1.6, 0.8)
        cr.set_source_rgb(*NAVY); cr.fill()
    return draw


def c_double(ang, bar=False):
    return lambda cr, f: paint(cr, lambda c: double_arrow(c, ang, bar=bar))


def c_pencil(cr, f):
    paint(cr, lambda c: rounded_poly(c, [(3.2, 20.8), (4.4, 15.6), (16.6, 3.4), (20.6, 7.4), (8.4, 19.6)], 0.9))
    navy_line(cr, [(5.0, 15.6), (8.4, 19.0)], 1.0)


CURSORS = {
    # name: (hot x, hot y, draw, frames, other names)
    'default': (3.4, 3.0, c_default, 1, ['left_ptr', 'arrow', 'top_left_arrow', 'right_ptr', 'center_ptr', 'draft_large', 'draft_small']),
    'pointer': (10.3, 2.4, c_pointer, 1, ['hand', 'hand1', 'hand2', 'pointing_hand', 'e29285e634086352946a0e7090d73106', '9d800788f1b08800ae810202380a0822']),
    'grab': (13, 12, c_grab, 1, ['openhand', 'fleur-hand', '5aca4d189052212118709018842178c0']),
    'grabbing': (13, 12, c_grab, 1, ['closedhand', 'dnd-none', '208530c400c041818281048008011002']),
    'text': (12, 12, c_text, 1, ['xterm', 'ibeam']),
    'vertical-text': (12, 12, c_vtext, 1, []),
    'wait': (12, 12, c_wait, 16, ['watch']),
    'progress': (3.4, 3.0, c_progress, 16, ['left_ptr_watch', 'half-busy', '00000000000000020006000e7e9ffc3f', '08e8e1c95fe2fc01f976f1e063a24ccd', '3ecb610c1bf2410f44200f48c40d3599']),
    'help': (3.4, 3.0, c_help, 1, ['question_arrow', 'whats_this', 'left_ptr_help', 'd9ce0ab605698f320427677b458ad60b', '5c6cd98b3f3ebcb1f9c7f1c204630408']),
    'context-menu': (3.4, 3.0, c_context, 1, []),
    'copy': (3.4, 3.0, c_copy, 1, ['dnd-copy', '1081e37283d90000800003c07f3ef6bf', '6407b0e94181790501fd1e167b474872']),
    'alias': (3.4, 3.0, c_alias, 1, ['dnd-link', 'link', '640fb0e74195791501fd1ed57b41487f', '3085a0e285430894940527032f8b26df']),
    'move': (12, 12, c_move, 1, ['fleur', 'dnd-move', 'all-scroll', 'size_all', '4498f0e0c1937ffe01fd06f973665830', '9081237383d90e509aa00f00170e968f']),
    'crosshair': (12, 12, c_crosshair, 1, ['cross', 'tcross', 'cross_reverse', 'diamond_cross', 'target']),
    'cell': (12, 12, c_cell, 1, ['plus']),
    'not-allowed': (12, 12, c_not_allowed, 1, ['crossed_circle', 'forbidden', 'no-drop', 'dnd-no-drop', 'pirate', '03b6e0fcb3499374a867c041f52298f0']),
    'zoom-in': (10, 10, c_zoom(1), 1, ['zoom_in']),
    'zoom-out': (10, 10, c_zoom(-1), 1, ['zoom_out']),
    'ew-resize': (12, 12, c_double(0), 1, ['e-resize', 'w-resize', 'h_double_arrow', 'sb_h_double_arrow', 'size_hor', 'left_side', 'right_side',
                                           '028006030e0e7ebffc7f7070c0600140', '14fef782d02440884392942c11205230']),
    'ns-resize': (12, 12, c_double(math.pi / 2), 1, ['n-resize', 's-resize', 'v_double_arrow', 'sb_v_double_arrow', 'size_ver', 'top_side', 'bottom_side',
                                                     '00008160000006810000408080010102', '2870a09082c103050810ffdffffe0204']),
    'nwse-resize': (12, 12, c_double(math.pi / 4), 1, ['nw-resize', 'se-resize', 'size_fdiag', 'bd_double_arrow', 'top_left_corner', 'bottom_right_corner',
                                                       'c7088f0f3e6c8088236ef8e1e3e70000']),
    'nesw-resize': (12, 12, c_double(-math.pi / 4), 1, ['ne-resize', 'sw-resize', 'size_bdiag', 'fd_double_arrow', 'top_right_corner', 'bottom_left_corner',
                                                        'fcf1c3c7cd4491d801f1e1c78f100000']),
    'col-resize': (12, 12, c_double(0, True), 1, ['split_h', 'sb_h_double_arrow_bar']),
    'row-resize': (12, 12, c_double(math.pi / 2, True), 1, ['split_v']),
    'pencil': (3.4, 20.6, c_pencil, 1, []),
}


def render(name, px, frame=0):
    hx, hy, draw, frames, _ = CURSORS[name]
    s = cairo.ImageSurface(cairo.FORMAT_ARGB32, px, px)
    cr = cairo.Context(s)
    cr.set_antialias(cairo.ANTIALIAS_BEST)
    cr.scale(px / GRID, px / GRID)
    draw(cr, frame)
    s.flush()
    return s, round(hx * px / GRID), round(hy * px / GRID)


def xcursor(name):
    """The Xcursor file: every size, every frame (premultiplied ARGB, little endian)."""
    frames = CURSORS[name][3]
    images = []
    for px in SIZES:
        for f in range(frames):
            s, hx, hy = render(name, px, f)
            data = bytes(s.get_data())
            stride = s.get_stride()
            rows = b''.join(data[y * stride:y * stride + px * 4] for y in range(px))
            if sys.byteorder != 'little':
                rows = b''.join(struct.pack('<I', *struct.unpack('=I', rows[i:i + 4])) for i in range(0, len(rows), 4))
            images.append((px, hx, hy, 60 if frames > 1 else 0, rows))
    head = struct.pack('<4sIII', b'Xcur', 16, 0x10000, len(images))
    pos = 16 + 12 * len(images)
    toc, chunks = b'', b''
    for px, hx, hy, delay, rows in images:
        toc += struct.pack('<III', 0xfffd0002, px, pos)
        chunk = struct.pack('<IIIIIIIII', 36, 0xfffd0002, px, 1, px, px, hx, hy, delay) + rows
        chunks += chunk
        pos += len(chunk)
    return head + toc + chunks


def write_scalable(out):
    """cursors_scalable/NAME/: SVG pictures + metadata.json. GNOME Shell 51 draws
    the pointer itself from these (it does not read the Xcursor files)."""
    base = os.path.join(out, 'cursors_scalable')
    for name, (hx, hy, draw, frames, aliases) in CURSORS.items():
        d = os.path.join(base, name)
        os.makedirs(d, exist_ok=True)
        meta = []
        for f in range(frames):
            fn = f'{name}.svg' if frames == 1 else f'{name}-{f + 1:02}.svg'
            surf = cairo.SVGSurface(os.path.join(d, fn), GRID, GRID)
            surf.set_document_unit(cairo.SVGUnit.PX)
            cr = cairo.Context(surf)
            draw(cr, f)
            surf.finish()
            entry = {'filename': fn, 'hotspot_x': round(hx), 'hotspot_y': round(hy), 'nominal_size': int(GRID)}
            if frames > 1:
                entry['delay'] = 60
            meta.append(entry)
        with open(os.path.join(d, 'metadata.json'), 'w') as fh:
            json.dump(meta, fh, indent=1)
        for a in aliases:
            p = os.path.join(base, a)
            if os.path.lexists(p):
                os.remove(p)
            os.symlink(name, p)


def write_theme(out):
    write_scalable(out)
    cur = os.path.join(out, 'cursors')
    os.makedirs(cur, exist_ok=True)
    with open(os.path.join(out, 'index.theme'), 'w') as f:
        f.write('[Icon Theme]\nName=MAN Cursors\nComment=MAN\'s mouse pointers\nInherits=Adwaita\n')
    with open(os.path.join(out, 'cursor.theme'), 'w') as f:
        f.write('[Icon Theme]\nName=MAN Cursors\nInherits=Adwaita\n')
    n = 0
    for name, (_, _, _, _, aliases) in CURSORS.items():
        with open(os.path.join(cur, name), 'wb') as f:
            f.write(xcursor(name))
        for a in aliases:
            p = os.path.join(cur, a)
            if os.path.lexists(p):
                os.remove(p)
            os.symlink(name, p)
        n += 1 + len(aliases)
    print(f'MAN Cursors: {len(CURSORS)} cursors, {n} names in {cur}')


def sheet(out):
    names = list(CURSORS)
    cols, cell = 7, 120
    rows = (len(names) + cols - 1) // cols
    s = cairo.ImageSurface(cairo.FORMAT_ARGB32, cols * cell, rows * cell)
    cr = cairo.Context(s)
    for i, name in enumerate(names):
        x, y = (i % cols) * cell, (i // cols) * cell
        cr.set_source_rgb(*((0.93, 0.94, 0.96) if (i // cols + i) % 2 else (0.25, 0.32, 0.45)))
        cr.rectangle(x, y, cell, cell); cr.fill()
        c, hx, hy = render(name, 64, 5)
        cr.set_source_surface(c, x + 28, y + 14); cr.paint()
        cr.set_source_rgb(1, 0, 0); cr.arc(x + 28 + hx, y + 14 + hy, 1.5, 0, 6.3); cr.fill()
        cr.set_source_rgb(0.5, 0.5, 0.5); cr.select_font_face('Sans'); cr.set_font_size(11)
        cr.move_to(x + 6, y + cell - 8); cr.show_text(name)
    s.write_to_png(out)


if __name__ == '__main__':
    if sys.argv[1] == '--sheet':
        sheet(sys.argv[2])
    elif sys.argv[1] == '--png':
        s, hx, hy = render(sys.argv[2], int(sys.argv[3]), int(sys.argv[5]) if len(sys.argv) > 5 else 0)
        s.write_to_png(sys.argv[4])
        print(hx, hy)
    else:
        write_theme(sys.argv[1])
