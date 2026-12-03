#!/usr/bin/env python3
# Settings → MAN Bar, the desktops and the Super key: adds the new strings to src/man-settings-po/LANG.po from
# tx-bar-*.txt ("lang: s0|s1|...", in the order of KEYS). Buttons get their mnemonic
# underscore here, at the start of the translation.
import re, sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
PO = HERE.parent.parent / 'src/man-settings-po'
sys.path.insert(0, str(PO))
import tool

KEYS = ['Open the Launcher', 'Open the Overview', 'Nothing', 'Smooth', 'Quick', 'Floating', 'Edge to Edge', 'MAN Navy', 'Black', 'Graphite', 'Accent Colour', 'Clear', 'Middle', 'MAN Bar is not available', 'Super Key', 'Super+1 to Super+9 go to Desktop 1 to 9. Super+Shift+1 to Super+Shift+9 move the window you are using there.', 'Press Once', 'Press Twice', 'Desktop Slide', 'Look', 'Style', 'Height', 'In pixels', 'App Icon Size', 'Corner Roundness', 'Glass Colour', 'Glass Strength', 'How much colour the glass has, in percent', 'Apps', 'Position', 'Dot Under Open Apps', 'Show in the Bar', 'MAN Button', 'Opens the launcher', 'Overview Button', 'Shows all windows and desktops', 'Desktops', 'Click a dot to go to that desktop, or scroll over them', 'What Is Playing', 'The Focus mode that is on', '_Reset to Defaults', 'Desktop %d', 'Change how the bar looks, what it shows and what the Super key does']

msgs = tool.msgs()
missing = [k for k in KEYS if k not in msgs]
if missing:
    sys.exit(f'not in code: {missing}')
done = 0
for f in sorted(HERE.glob('tx-bar-*.txt')):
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
