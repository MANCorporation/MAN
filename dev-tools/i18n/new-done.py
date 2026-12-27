#!/usr/bin/env python3
# man-installer 3.23.1: what the system helper says when it is done, in
# man-installer/po/LANG.po, from tx-done.txt ("lang: s0|s1|..." in the order of
# KEYS; s1 is the second sentence of the encryption message).
import re, sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
PO = HERE.parent.parent / 'man-installer/po'
sys.path.insert(0, str(PO))
from extract import messages, write_po
src = (PO / 'build-mo.py').read_text(encoding='utf-8').split('if __name__')[0]
g = {'__file__': str(PO / 'build-mo.py'), '__name__': 'tool'}
exec(compile(src, 'build-mo.py', 'exec'), g)
KEYS = ['MAN is ready.', 'MAN is ready. After the restart, your disk is encrypted in the background while you use the computer.',
        'MAN was installed on {disk} ({path}).', 'Snapshot “{name}” created.', 'Snapshot deleted.', 'Snapshot settings saved.',
        'The system will be restored to “{name}” when you restart.',
        'MAN {version} is ready to install. Restart the computer to finish.', '“{disk}” is erased.']
msgs = messages()
if [k for k in KEYS if k not in msgs]:
    sys.exit('not in code: %s' % [k for k in KEYS if k not in msgs])
lines = [l for l in (HERE / 'tx-done.txt').read_text(encoding='utf-8').splitlines() if l.strip()]
langs = [l.partition(': ')[0] for l in lines]
want = sorted(p.stem for p in PO.glob('*.po') if p.stem != '--help')
if sorted(langs) != want:
    sys.exit(f'languages differ: {set(langs) ^ set(want)}')
ph = lambda s: sorted(re.findall(r'\{[a-z_]+\}', s))
new = {}
for l in lines:
    lang, _, rest = l.partition(': ')
    parts = [p.strip() for p in rest.split('|')]
    if len(parts) != len(KEYS) or not all(parts):
        sys.exit(f'{lang}: {len(parts)} strings, want {len(KEYS)}')
    parts[1] = parts[0] + ('' if lang in ('ja', 'zh_CN', 'zh_TW') else ' ') + parts[1]
    tx = dict(g['read_po'](PO / f'{lang}.po'))
    for k, t in zip(KEYS, parts):
        if ph(k) != ph(t):
            sys.exit(f'{lang}: placeholders in {t}')
        tx[k] = t
    lost = [m for m in msgs if not tx.get(m)]
    if lost:
        sys.exit(f'{lang}: untranslated {lost[:3]}')
    new[lang] = tx
for lang, tx in new.items():
    write_po(str(PO / f'{lang}.po'), msgs, tx, lang)
write_po(str(PO / 'man-installer.pot'), msgs)
print(len(new), 'languages,', len(msgs), 'messages')
