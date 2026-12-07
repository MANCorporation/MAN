#!/usr/bin/env python3
"""trailer-music.py OUT.wav — MAN's own trailer music, made from scratch with
numpy (no samples, no loops from anywhere): detuned-saw pads, sub bass, pluck
arpeggios, synthesized drums, risers, whooshes and impacts, with a generated
reverb. Timing comes from trailer_plan.py so the hits land on the cuts.
Needs numpy: run with Blender's Python, e.g.
  tools/blender-5.2.5-linux-x64/5.2/python/bin/python3.13 -I dev-tools/video/trailer-music.py video/trailer/music.wav
"""
import os, sys, wave
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import trailer_plan as P

SR = 48000
N = int((P.BARS * P.BAR + 4) * SR)          # plus a few seconds of tail
rng = np.random.default_rng(10)
L = np.zeros(N)
R = np.zeros(N)
REV_L = np.zeros(N)                           # sends into the reverb
REV_R = np.zeros(N)


def s(sec):
    return int(round(sec * SR))


def midi(m):
    return 440.0 * 2 ** ((m - 69) / 12)


def add(sig, at, gain=1.0, pan=0.0, rev=0.0):
    """Mix a mono signal in at time 'at' (s), pan -1..1, reverb send."""
    i = s(at)
    if i >= N:
        return
    sig = sig[:N - i]
    gl, gr = np.cos((pan + 1) * np.pi / 4), np.sin((pan + 1) * np.pi / 4)
    L[i:i + len(sig)] += sig * gain * gl * 1.414
    R[i:i + len(sig)] += sig * gain * gr * 1.414
    if rev:
        REV_L[i:i + len(sig)] += sig * gain * rev * gl
        REV_R[i:i + len(sig)] += sig * gain * rev * gr


def env(n, a=0.01, d=0.1, sus=0.7, r=0.2, length=None):
    """ADSR envelope over n samples (note held for 'length' s, then release)."""
    t = np.arange(n) / SR
    hold = length if length is not None else n / SR - r
    e = np.where(t < a, t / max(a, 1e-6),
                 np.where(t < a + d, 1 - (1 - sus) * (t - a) / max(d, 1e-6), sus))
    rel = np.clip(1 - (t - hold) / max(r, 1e-6), 0, 1)
    return e * np.where(t > hold, rel, 1)


def saw(freq, dur, bright=1.0, detune=0.0, phase=None):
    """Band-limited saw by adding harmonics; 'bright' sets how many are loud
    (a gentle built-in low-pass)."""
    n = s(dur)
    t = np.arange(n) / SR
    f = freq * 2 ** (detune / 1200)
    ph = rng.uniform(0, 2 * np.pi) if phase is None else phase
    out = np.zeros(n)
    k = 1
    while k * f < min(SR / 2.2, 16000):
        w = (1 / k) * np.exp(-(k - 1) / (2 + 14 * bright))
        if w < 1e-3:
            break
        out += w * np.sin(2 * np.pi * k * f * t + k * ph)
        k += 1
    return out


def noise(n):
    return rng.standard_normal(n)


def band(sig, lo, hi):
    """Band-pass by FFT mask (smooth edges)."""
    F = np.fft.rfft(sig)
    f = np.fft.rfftfreq(len(sig), 1 / SR)
    m = 1 / (1 + (lo / np.maximum(f, 1)) ** 4) / (1 + (f / hi) ** 4)
    return np.fft.irfft(F * m, len(sig))


def sweep(sig, f0, f1, width=1.0, chunk=2048):
    """Band-pass sweeping from f0 to f1 (log), chunk by chunk with overlap."""
    n = len(sig)
    out = np.zeros(n + chunk)
    win = np.hanning(chunk)
    hop = chunk // 2
    padded = np.concatenate([sig, np.zeros(chunk)])
    f = np.fft.rfftfreq(chunk, 1 / SR)
    for i in range(0, n, hop):
        c = f0 * (f1 / f0) ** min(1, i / max(n - 1, 1))
        m = np.exp(-0.5 * (np.log2(np.maximum(f, 1) / c) / width) ** 2)
        out[i:i + chunk] += np.fft.irfft(np.fft.rfft(padded[i:i + chunk] * win) * m, chunk)
    return out[:n]


# ── instruments ──
def pad(notes, at, dur, gain, bright=0.35, rev=0.5):
    for j, m in enumerate(notes):
        for d in (-11, -4, 3, 10):
            v = saw(midi(m), dur + 1.5, bright, d) * env(s(dur + 1.5), a=0.9, d=0.5, sus=0.85, r=1.4, length=dur)
            add(v, at, gain / len(notes) * 0.35, pan=(d / 14) * 0.9, rev=rev)


def sub(m, at, dur, gain):
    n = s(dur)
    t = np.arange(n) / SR
    v = np.sin(2 * np.pi * midi(m) * t) + 0.25 * np.sin(4 * np.pi * midi(m) * t)
    add(np.tanh(1.5 * v) * env(n, a=0.01, d=0.2, sus=0.8, r=0.08, length=dur - 0.08), at, gain)


def pluck(m, at, gain, pan=0.0):
    dur = 0.9
    n = s(dur)
    t = np.arange(n) / SR
    v = saw(midi(m), dur, 0.25) * np.exp(-t * 9) + 0.4 * np.sin(2 * np.pi * midi(m + 12) * t) * np.exp(-t * 14)
    add(v * env(n, a=0.002, d=0.05, sus=1, r=0.3), at, gain, pan, rev=0.35)


def kick(at, gain=1.0):
    n = s(0.45)
    t = np.arange(n) / SR
    f = 45 + 110 * np.exp(-t * 32)
    ph = 2 * np.pi * np.cumsum(f) / SR
    v = np.sin(ph) * np.exp(-t * 6.5) + 0.3 * band(noise(n), 1500, 6000) * np.exp(-t * 120)
    add(np.tanh(1.8 * v), at, gain)


def clap(at, gain=1.0):
    n = s(0.35)
    t = np.arange(n) / SR
    e = sum(np.exp(-np.maximum(t - o, 0) * 60) * (t >= o) for o in (0, 0.011, 0.022)) + 0.5 * np.exp(-t * 18)
    add(band(noise(n), 900, 5000) * e * 0.5, at, gain, rev=0.3)


def hat(at, gain=1.0, open_=False):
    n = s(0.25 if open_ else 0.06)
    t = np.arange(n) / SR
    v = band(noise(n), 7000, 16000) * np.exp(-t * (14 if open_ else 70))
    add(v, at, gain, pan=0.25)


def impact(at, gain=1.0):
    n = s(3.5)
    t = np.arange(n) / SR
    f = 32 + 70 * np.exp(-t * 9)
    boom = np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t * 1.6)
    crack = band(noise(n), 200, 9000) * np.exp(-t * 7)
    add(np.tanh(2 * boom) * 0.9 + crack * 0.35, at, gain, rev=0.6)


def whoosh(peak, gain=1.0, length=1.4):
    n = s(length)
    t = np.arange(n) / SR
    up = sweep(noise(n), 250, 6000, 0.7)
    shape = np.clip(t / (length * 0.8), 0, 1) ** 2.5 * np.exp(-np.maximum(t - length * 0.8, 0) * 18)
    v = up * shape
    add(v / (np.abs(v).max() + 1e-9), peak - length * 0.8, gain, pan=0, rev=0.4)


def riser(at, dur, gain=1.0):
    n = s(dur)
    t = np.arange(n) / SR
    nz = sweep(noise(n), 300, 9000, 0.8) * (t / dur) ** 2
    f = midi(50) * 2 ** (2 * t / dur)
    tone = np.sin(2 * np.pi * np.cumsum(f) / SR) * (t / dur) ** 3 * 0.3
    v = nz / (np.abs(nz).max() + 1e-9) + tone
    add(v, at, gain, rev=0.5)


def shimmer(at, dur, gain):
    for m, p in ((86, -0.6), (90, 0.6), (93, -0.2), (98, 0.3)):
        n = s(dur)
        t = np.arange(n) / SR
        v = np.sin(2 * np.pi * midi(m) * t) * (0.6 + 0.4 * np.sin(2 * np.pi * 0.3 * t + p * 3))
        add(v * env(n, a=1.2, d=0.5, sus=0.8, r=2.0, length=dur - 2.0), at, gain * 0.25, p, rev=0.9)


# ── the song ──
B, T = P.BAR, P.t
# D minor colours: Dm - Bb - F - C (two bars each), MAN's "calm but going somewhere"
PROG = [(50, [62, 65, 69, 72]), (46, [62, 65, 70, 74]), (53, [60, 65, 69, 72]), (48, [60, 64, 67, 72])]

# 1) Laptop (bars 0-8): dark pad, sub pulse, ticking hats, swelling
for i in range(4):
    root, ch = PROG[i % 4]
    pad(ch[:3], T(2 * i), 2 * B, 0.25 + 0.12 * i, bright=0.15 + 0.06 * i)
    for b in range(8):
        sub(root - 12, T(2 * i) + b * P.BEAT, 0.12, 0.06 + 0.04 * i)
for k in range(4 * 8):                     # quiet 8th-note ticks from bar 4
    if k >= 16:
        hat(T(0) + k * P.BEAT, 0.08 + 0.008 * (k - 16))
riser(T(5), T(8) - T(5), 0.35)

# 2) Montage (bars 8-24): full groove
for bar in range(8, 24):
    root, ch = PROG[(bar // 2) % 4]
    at = T(bar)
    if bar % 2 == 0:
        pad(ch, at, 2 * B, 0.7, bright=0.32)
    for b in range(4):
        beat = at + b * P.BEAT
        kick(beat, 0.75)
        if b in (1, 3):
            clap(beat, 0.55)
        for h in range(2):
            hat(beat + h * P.BEAT / 2 + P.BEAT / 4, 0.25, open_=(h == 1 and b == 3))
        # off-beat bass (ducked away from the kick)
        sub(root - 12, beat + P.BEAT / 2, P.BEAT / 2 - 0.02, 0.28)
    arp = ch + [ch[1] + 12, ch[2] + 12, ch[1] + 12, ch[0] + 12]
    for k in range(8):
        pluck(arp[k] + (12 if bar >= 16 else 0), at + k * P.BEAT / 2, 0.22, pan=-0.4 + 0.8 * (k % 2))
riser(T(14), T(16) - T(14), 0.35)

# 3) Pull-back (bars 24-26): drums out, pad + riser into the logo
pad([62, 65, 69, 74], T(24), 2 * B, 0.7, bright=0.25)
riser(T(24), T(26) - T(24), 0.7)
for k in range(8):
    pluck([74, 77, 81, 86][k % 4], T(24) + k * P.BEAT / 2, 0.16 * (1 - k / 10), pan=0.5 - (k % 2))

# 4) Logo (bars 26-32): big hit, wide warm chord, shimmer, fade
impact(T(26), 1.0)
pad([50, 57, 62, 65, 69, 74], T(26), 5.5 * B, 0.9, bright=0.3, rev=0.7)
sub(38, T(26), 2 * B, 0.18)
shimmer(T(26.25), 5.5 * B, 0.5)

for h in P.HITS[:-1]:
    impact(T(h), 0.75)
for w in P.WHOOSHES:
    whoosh(T(w) + 0.25, 0.45)

# ── sidechain: duck everything but drums around each montage kick ──
duck = np.ones(N)
for bar in range(8, 24):
    for b in range(4):
        i = s(T(bar) + b * P.BEAT)
        k = np.arange(s(P.BEAT))
        seg = 1 - 0.45 * np.exp(-k / SR * 10)
        duck[i:i + len(k)] = np.minimum(duck[i:i + len(k)], seg[:N - i])

# ── reverb: generated room-ish impulse (stereo noise, 2.6 s decay) ──
def reverb(x, seed):
    g = np.random.default_rng(seed)
    n = s(2.6)
    t = np.arange(n) / SR
    ir = g.standard_normal(n) * np.exp(-t * 2.6)
    ir = band(ir, 180, 9000)
    ir[:s(0.02)] *= np.linspace(0, 1, s(0.02))
    size = 1 << int(np.ceil(np.log2(len(x) + n)))
    y = np.fft.irfft(np.fft.rfft(x, size) * np.fft.rfft(ir, size), size)[:len(x)]
    return y / np.sqrt(np.sum(ir ** 2))

L = L * duck + 0.35 * reverb(REV_L, 1)
R = R * duck + 0.35 * reverb(REV_R, 2)

# ── master: gentle low cut, soft clip, fade, normalize ──
L, R = band(L, 35, 20000), band(R, 35, 20000)
end = s(P.BARS * P.BAR + 3)
fade = np.ones(N)
fade[s(P.BARS * P.BAR - 2):] = np.clip(1 - (np.arange(N - s(P.BARS * P.BAR - 2)) / SR) / 5, 0, 1)
L, R = L * fade, R * fade
pk = max(np.abs(L).max(), np.abs(R).max())
L, R = np.tanh(1.1 * L / pk) / np.tanh(1.1), np.tanh(1.1 * R / pk) / np.tanh(1.1)
L, R = L[:end] * 0.89, R[:end] * 0.89                    # -1 dBFS
pcm = (np.stack([L, R], 1) * 32767).astype('<i2')
with wave.open(sys.argv[1], 'wb') as w:
    w.setnchannels(2)
    w.setsampwidth(2)
    w.setframerate(SR)
    w.writeframes(pcm.tobytes())
print(f'{sys.argv[1]}: {len(L) / SR:.1f} s')
