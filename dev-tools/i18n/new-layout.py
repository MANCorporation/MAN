#!/usr/bin/env python3
# Settings → Multitasking → Desktop Layout: adds the new strings to src/man-settings-po/LANG.po from
# tx-layout-*.txt ("lang: s0|s1|...", in the order of KEYS). Buttons get their mnemonic
# underscore here, at the start of the translation.
import re, sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
PO = HERE.parent.parent / 'src/man-settings-po'
sys.path.insert(0, str(PO))
import tool

KEYS = ['MAN Bar', 'Top Bar and Dock', 'Desktop Layout', 'Layout', 'MAN Bar: one bar at the bottom with your apps, status and clock. Top Bar and Dock: the clock on top, apps in a dock.']

msgs = tool.msgs()
missing = [k for k in KEYS if k not in msgs]
if missing:
    sys.exit(f'not in code: {missing}')
done = 0
for f in sorted(HERE.glob('tx-layout-*.txt')):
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
