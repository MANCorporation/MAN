#!/usr/bin/env python3
# MAN Bar pills and the small player (desktop 1.11, Settings man22): adds the new strings to src/man-settings-po/LANG.po from
# tx-pills-*.txt ("lang: s0|s1|...", in the order of KEYS). Buttons get their mnemonic
# underscore here, at the start of the translation.
import re, sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
PO = HERE.parent.parent / 'src/man-settings-po'
sys.path.insert(0, str(PO))
import tool

KEYS = ['Click it for a small player', 'Alarms, Timers and Stopwatch', 'From Clocks. An alarm shows when it rings within 12 hours', 'Screen Recording', 'How long it has been recording. Click it to stop', 'Previous', 'Play', 'Next', 'Pause']

msgs = tool.msgs()
missing = [k for k in KEYS if k not in msgs]
if missing:
    sys.exit(f'not in code: {missing}')
done = 0
for f in sorted(HERE.glob('tx-pills-*.txt')):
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
