#!/usr/bin/env python3
# Settings → Focus: adds the new strings to src/man-settings-po/LANG.po from
# tx-focus-*.txt ("lang: s0|s1|...", in the order of KEYS). Buttons get their mnemonic
# underscore here, at the start of the translation.
import re, sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
PO = HERE.parent.parent / 'src/man-settings-po'
sys.path.insert(0, str(PO))
import tool

KEYS = ['Do Not Disturb', 'Sleep', 'Work', 'Personal', 'Every day', 'Weekdays', 'Weekends', 'Turns on %s–%s, %s', 'Turns on by hand', 'No apps allowed', 'Allowed apps: %u', '%s is on', 'Focus is off', 'New Focus Mode', 'Name', '_Add', 'Delete “%s”?', '_Delete', 'Allowed Apps', 'These apps may still show notifications while this mode is on. Notifications from other apps wait quietly in the notification list.', '_Add App…', 'Schedule', 'Turn On Automatically', 'From', 'To', 'Days', '_Delete Mode…', 'Focus', 'Focus keeps notifications quiet so you can concentrate. Choose which apps may still reach you, and when each mode turns on by itself.', 'Turn _Off', 'Modes', 'Add _Focus Mode…', 'Focus is not available', 'Focus Settings', 'Silence notifications, except from the apps you choose']

msgs = tool.msgs()
missing = [k for k in KEYS if k not in msgs]
if missing:
    sys.exit(f'not in code: {missing}')
done = 0
for f in sorted(HERE.glob('tx-focus-*.txt')):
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
