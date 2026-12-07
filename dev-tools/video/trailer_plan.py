# The MAN trailer's timing, shared by the music (trailer-music.py) and the edit
# (make-trailer.py) so every cut lands on the beat. 120 BPM: a beat is 0.5 s,
# a bar (4 beats) is 2 s.
BPM = 120
BEAT = 60 / BPM
BAR = 4 * BEAT
BARS = 32                      # 64 s

# Sections, in bars (start, end)
LAPTOP = (0, 8)                # 3D laptop on black, ends pushing into the screen
MONTAGE = (8, 24)              # MAN close-ups, cuts on bar/half-bar lines
PULLBACK = (24, 26)            # back out to the laptop, music breaks down + riser
LOGO = (26, 32)                # MAN logo, website, TEST note; music tail

HITS = [8, 16, 26]             # big impacts (bar numbers)
WHOOSHES = [7.5, 15.75, 25.5]  # whoosh peaks just before cuts


def t(bar):
    """Seconds at a bar number (may be fractional)."""
    return bar * BAR
