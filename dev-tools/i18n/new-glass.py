#!/usr/bin/env python3
# Settings → Appearance → Glass Effects: adds the new strings to src/man-settings-po/LANG.po from
# tx-glass-*.txt ("lang: s0|s1|...", in the order of KEYS). Buttons get their mnemonic
# underscore here, at the start of the translation.
import re, sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
PO = HERE.parent.parent / 'src/man-settings-po'
sys.path.insert(0, str(PO))
import tool

KEYS = ['This computer is fast enough, so glass is on.', 'MAN runs in a virtual machine, so glass is off.', 'This computer has no driver for fast graphics, so glass is off.', 'The graphics of this computer are too slow for glass, so it is off.', 'This computer has too little memory for glass, so it is off.', 'The processor of this computer is too slow for glass, so it is off.', 'MAN does not know the graphics of this computer, so glass is off.', 'MAN has not checked this computer yet, so glass is off.', 'Glass is always on. Turn it off if the desktop feels slow.', 'Glass is off: the desktop is solid and as fast as it can be.', 'On', 'Off', 'Glass Effects', 'See-Through Windows', 'App windows show a blur of what is behind them', 'Smooth Animations', 'Windows open and close with a softer motion', 'Glass', 'See-through, blurred and shiny surfaces with smooth animations. Automatic turns them on only on computers fast enough for them.']

msgs = tool.msgs()
missing = [k for k in KEYS if k not in msgs]
if missing:
    sys.exit(f'not in code: {missing}')
done = 0
for f in sorted(HERE.glob('tx-glass-*.txt')):
    for ln in f.read_text(encoding='utf-8').splitlines():
        if not ln.strip():
            continue
        lang, _, rest = ln.partition(': ')
        parts = rest.split('|')
        if len(parts) != len(KEYS) or not all(p.strip() for p in parts):
            sys.exit(f'{lang}: {len(parts)} strings')
        tx = tool.read_po(PO / f'{lang}.po')
        for k, t in zip(KEYS, parts):
            if re.findall(r'%[a-z]', k) != re.findall(r'%[a-z]', t):
                sys.exit(f'{lang}: format in {t}')
            tx[k] = '_' + t if '_' in k else t
        lost = [m for m in msgs if m not in tx]
        if lost:
            sys.exit(f'{lang}: untranslated {lost[:3]}')
        tool.write_po(PO / f'{lang}.po', msgs, tx, lang)
        done += 1
print(done, 'languages,', len(msgs), 'messages')
