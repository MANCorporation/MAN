#!/usr/bin/env python3
# check-chronos.py [files…]: counts and placeholders of tx-chronos-*.txt, without writing .po files.
import json, re, sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
KEYS = json.loads((HERE / 'msgs-3.19.0.json').read_text(encoding='utf-8'))['keys']
files = [Path(f) for f in sys.argv[1:]] or sorted(HERE.glob('tx-chronos-*.txt'))
langs = []
bad = 0
for f in files:
    for ln in f.read_text(encoding='utf-8').splitlines():
        if not ln.strip():
            continue
        lang, _, rest = ln.partition(': ')
        parts = [p.strip() for p in rest.split('|')]
        langs.append(lang)
        if len(parts) != len(KEYS):
            print(f'{f.name} {lang}: {len(parts)} strings'); bad += 1; continue
        for i, (k, t) in enumerate(zip(KEYS, parts)):
            if not t or sorted(re.findall(r'\{[a-z_]+\}', k)) != sorted(re.findall(r'\{[a-z_]+\}', t)):
                print(f'{lang} #{i}: {t!r} for {k!r}'); bad += 1
po = {p.stem for p in (HERE.parent.parent / 'man-installer/po').glob('*.po')}
print(len(langs), 'languages ok' if not bad else f'{bad} problems', '· still missing:', ' '.join(sorted(po - set(langs))))
