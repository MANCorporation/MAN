#!/usr/bin/env python3
"""update.py SITE: the front page shows the MAN film (YouTube QcGpM65ylYw) in place of the trailer, in all languages.

SITE is the web root (a local copy). Stops before writing anything if the front page is not the expected one."""
import importlib.util, json, pathlib, re, shutil, sys
here = pathlib.Path(__file__).resolve().parent
root = pathlib.Path(sys.argv[1]).resolve()
OLD, NEW = '6W5LHYKHnEc', 'QcGpM65ylYw'
def once(s, old, new, n=1):
    if s.count(old) != n: sys.exit(f'the website is not what I expected ({s.count(old)}x, not {n}x): {old[:90]}')
    return s.replace(old, new)
p = root / 'index.html'
s = open(p, encoding='utf-8', newline='').read()
s = once(s, OLD, NEW, 2)
s = once(s, 'MAN trailer · 1:04 · music made for MAN. <a ', 'MAN trailer · 1:07 · <a ')
s = once(s, ' · <a href="video/MAN-trailer.mp4?v=3" download="MAN-trailer.mp4">Download the video</a> (49 MB)</p>', '</p>')
s = once(s, '<div class="videoask">', '<div class="videoask" style="background-image:linear-gradient(rgba(var(--navy),.78),rgba(var(--navy),.78)),url(images/film-poster.webp)">')
OLDT = 'MAN trailer · 1:04 · music made for MAN. <a1>Watch on YouTube</a1> · <a2>Download the video</a2> (49 MB)'
# The caption without the music and the download, cut out of the existing translations.
langs = {}
for f in sorted((root / 'i18n').glob('*.json')):
    if f.name[0] == '.' or f.stem == 'dates': continue
    t = json.loads(f.read_text(encoding='utf-8'))
    m = re.fullmatch(r'(.*MAN.*?) · 1:04 · [^<]*(<a1>[^<]+</a1>) · <a2>.*', t.get(OLDT, ''))
    if not m: sys.exit(f'{f.stem}: caption')
    langs[f.stem] = t | {'MAN trailer · 1:07 · <a1>Watch on YouTube</a1>': f'{m[1]} · 1:07 · {m[2]}'}
if len(langs) != 71: sys.exit(f'{len(langs)} languages')
with open(p, 'w', encoding='utf-8', newline='') as f: f.write(s)
shutil.copyfile(here / 'film-poster.webp', root / 'images/film-poster.webp')
spec = importlib.util.spec_from_file_location('translate', root / 'tools/translate.py')
sys.dont_write_bytecode = True
tool = importlib.util.module_from_spec(spec); spec.loader.exec_module(tool)
en = tool.english()
for lang, t in langs.items():
    with open(root / f'i18n/{lang}.json', 'w', encoding='utf-8', newline='') as f:
        f.write(json.dumps({k: t[k] for k in en if k in t}, ensure_ascii=False, indent=1) + '\n')
tool.build()
sys.exit(1 if tool.check() else 0)
