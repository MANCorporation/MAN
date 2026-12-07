#!/usr/bin/env python3
"""make-trailer.py [--preview] [--from S] [--to S] — cut the MAN trailer.

A small compositor (cairo + Pango) instead of an ffmpeg filter graph, so
zooms are smooth (sub-pixel) and text, flashes and the end card are drawn
exactly. Sources:
  video/trailer/laptop/<shot>/####.png  Blender shots (trailer-laptop.py)
  video/trailer/takes/<name>/take.mp4   VM takes filmed slow (slow.txt = F)
  video/trailer/music.wav               trailer-music.py
Timing comes from trailer_plan.py (120 BPM, a bar = 2 s).
Output: video/MAN-trailer.mp4 (1920x1080, 30 fps), or video/trailer/preview.mp4
with --preview (960x540, fast)."""
import os, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
if '--preview' in sys.argv:
    os.environ['TRAILER_PREVIEW'] = '1'
import cairo
from make_trailer_lib import R, V, PREVIEW, FPS, OW, OH
import trailer_plan as P


def render(t0, t1):
    out = f'{R}/video/trailer/preview.mp4' if PREVIEW else f'{R}/video/MAN-trailer.mp4'
    music = f'{V}/music.wav'
    # two-pass loudness (-14 LUFS): measure the faded piece, then normalize it exactly
    import json, re
    fade = f'afade=t=out:st={max(0, t1 - t0 - 1.5):.2f}:d=1.5'
    m = subprocess.run(['ffmpeg', '-hide_banner', '-ss', f'{t0:.3f}', '-t', f'{t1 - t0:.3f}', '-i', music, '-af',
                        f'{fade},loudnorm=I=-14:TP=-1.5:LRA=11:print_format=json', '-f', 'null', '-'],
                       capture_output=True, text=True).stderr
    j = json.loads(re.findall(r'\{[^{}]*\}', m)[-1])
    norm = f'{V}/music-final.wav'
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-ss', f'{t0:.3f}', '-t', f'{t1 - t0:.3f}', '-i', music, '-af',
                    f"{fade},loudnorm=I=-14:TP=-1.5:LRA=11:measured_I={j['input_i']}:measured_TP={j['input_tp']}:"
                    f"measured_LRA={j['input_lra']}:measured_thresh={j['input_thresh']}:offset={j['target_offset']}:linear=true",
                    '-ar', '48000', norm], check=True)
    enc = subprocess.Popen(
        ['ffmpeg', '-v', 'error', '-y', '-f', 'rawvideo', '-pix_fmt', 'bgra', '-s', f'{OW}x{OH}', '-r', str(FPS),
         '-i', '-', '-i', norm,
         '-c:a', 'aac', '-b:a', '256k',
         '-c:v', 'libx264', '-preset', 'ultrafast' if PREVIEW else 'slow', '-crf', '26' if PREVIEW else '16',
         '-pix_fmt', 'yuv420p', '-movflags', '+faststart', '-shortest', out], stdin=subprocess.PIPE)
    surf = cairo.ImageSurface(cairo.FORMAT_ARGB32, OW, OH)
    cr = cairo.Context(surf)
    from trailer_cut import CUT as cut
    open_src = {}
    n0, n1 = int(round(t0 * FPS)), int(round(t1 * FPS))
    for n in range(n0, n1):
        t = n / FPS
        cr.set_source_rgb(0, 0, 0)
        cr.paint()
        for c in cut:
            if c['a'] <= t < c['b']:
                c['draw'](cr, c, t, open_src)
        # close sources whose clip is over
        for key in [k for k in open_src if not any(c['a'] <= t + 1 / FPS < c['b'] and c.get('key') == k for c in cut)]:
            open_src.pop(key).close()
        surf.flush()
        enc.stdin.write(bytes(surf.get_data()))
        if n % 150 == 0:
            print(f'{t:5.1f} s', flush=True)
    enc.stdin.close()
    enc.wait()
    print(out)


if __name__ == '__main__':
    a = sys.argv
    t0 = float(a[a.index('--from') + 1]) if '--from' in a else 0.0
    t1 = float(a[a.index('--to') + 1]) if '--to' in a else P.BARS * P.BAR
    render(t0, t1)
