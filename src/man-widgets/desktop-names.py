#!/usr/bin/env python3
"""desktop-names.py FILE.desktop...: Name[..] and Comment[..] from locales/*.json."""
import json, sys
from pathlib import Path
words = {p.stem: json.loads(p.read_text(encoding='utf-8')) for p in sorted((Path(__file__).resolve().parent / 'locales').glob('*.json'))}
for f in map(Path, sys.argv[1:]):
    out = []
    for line in f.read_text(encoding='utf-8').splitlines():
        out.append(line)
        key, _, text = line.partition('=')
        if key in ('Name', 'Comment'):
            out += [f'{key}[{lang}]={w[text]}' for lang, w in words.items() if w.get(text)]
    f.write_text('\n'.join(out) + '\n', encoding='utf-8')
