#!/usr/bin/env python3
"""strings.py: the English texts of MAN Widgets, its gallery and widgets, and Copy Text, as a JSON list
(their translations: locales/LANG.json). `strings.py check` looks for missing or left-over ones."""
import json, re, sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
S = r"""'((?:[^'\\]|\\.)*)'"""
def strings():
    found = []
    def add(t):
        t = t.replace("\\'", "'")
        if t and t not in found: found.append(t)
    for f in [HERE.parent / 'man-desktop/man-widgets/extension.js', HERE.parent / 'man-desktop/man-look/copytext.js', HERE / 'host/man-widgets-host', HERE / 'host/man-widget-gallery']:
        for m in re.finditer(r'\bt\(' + S, f.read_text()): add(m[1])
    for d in sorted((HERE / 'widgets').iterdir()):
        info = json.loads((d / 'widget.json').read_text())
        add(info['name']); add(info['description'])
        for s in info.get('settings', []):
            add(s['label'])
            for c in s.get('choices', []):
                if c[1][0] != '°': add(c[1])
        page = (d / 'index.html').read_text()
        for m in re.finditer(r'man\.t\(' + S, page): add(m[1])
        for m in re.finditer(r'data-t="([^"]+)"', page): add(m[1])
    for m in re.finditer(r"'(This (?:is not a widget file|widget needs a newer MAN)\.|A widget of MAN has this id already\.)'", (HERE / 'host/man-widget').read_text()): add(m[1])
    for d in (HERE / 'data/com.man.WidgetGallery.desktop', HERE.parent / 'man-copy-text/com.man.CopyText.desktop'):
        for m in re.finditer(r'^(?:Name|Comment)=(.*)$', d.read_text(), re.M): add(m[1])
    return found
if __name__ == '__main__':
    want = strings()
    if sys.argv[1:] == ['check']:
        bad = 0
        for f in sorted((HERE / 'locales').glob('*.json')):
            have = json.loads(f.read_text())
            missing = [s for s in want if not have.get(s)]; extra = [s for s in have if s not in want]
            wrong = [s for s in want if have.get(s) and s.count('%s') != have[s].count('%s')]
            if missing or extra or wrong: bad += 1; print(f.stem, 'missing', missing[:3], 'left over', extra[:3], 'wrong %s', wrong[:3])
        print(len(list((HERE / 'locales').glob('*.json'))), 'languages,', len(want), 'texts,', bad, 'with mistakes'); sys.exit(bool(bad))
    print(json.dumps(want, ensure_ascii=False, indent=0))
