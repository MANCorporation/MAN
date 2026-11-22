#!/usr/bin/env python3
# man-installer 3.19.0: Chronos, MAN Disks and their Setup/Recovery pages in
# man-installer/po/LANG.po, from tx-chronos-*.txt ("lang: s0|s1|...", in the
# order of msgs-3.19.0.json "keys"; "\n" = new line). Names in "keep" stay
# English. Mnemonics ("_Erase") are made from the plain text.
import json, re, sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
PO = HERE.parent.parent / 'man-installer/po'
sys.path.insert(0, str(PO))
from extract import messages, write_po
spec = json.loads((HERE / 'msgs-3.19.0.json').read_text(encoding='utf-8'))
KEYS, KEEP = spec['keys'], spec['keep']
src = (PO / 'build-mo.py').read_text(encoding='utf-8').split('if __name__')[0]
g = {'__file__': str(PO / 'build-mo.py'), '__name__': 'tool'}
exec(compile(src, 'build-mo.py', 'exec'), g)
msgs = messages()
for k in KEYS + KEEP:
    if k not in msgs:
        sys.exit(f'not in code: {k}')
done = 0
for f in sorted(HERE.glob('tx-chronos-*.txt')):
    for ln in f.read_text(encoding='utf-8').splitlines():
        if not ln.strip():
            continue
        lang, _, rest = ln.partition(': ')
        parts = [p.strip().replace('\\n', '\n') for p in rest.split('|')]
        if len(parts) != len(KEYS) or not all(parts):
            sys.exit(f'{f.name} {lang}: {len(parts)} strings, want {len(KEYS)}')
        tx = dict(g['read_po'](PO / f'{lang}.po'))
        for k in KEEP:
            tx[k] = k
        for k, t in zip(KEYS, parts):
            if sorted(re.findall(r'\{[a-z_]+\}', k)) != sorted(re.findall(r'\{[a-z_]+\}', t)):
                sys.exit(f'{lang}: placeholders in {t}')
            if k.startswith('_'):
                key = k[1]
                t = t.lstrip('_')
                t = f'{t}(_{key})' if lang in ('ja', 'ko', 'zh_CN', 'zh_TW') else '_' + t
            tx[k] = t
        lost = [m for m in msgs if m not in tx]
        if lost:
            sys.exit(f'{lang}: untranslated {lost[:3]}')
        write_po(str(PO / f'{lang}.po'), msgs, tx, lang)
        done += 1
print(done, 'languages,', len(msgs), 'messages')
