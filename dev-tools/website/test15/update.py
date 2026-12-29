#!/usr/bin/env python3
"""update.py SITE: puts MAN 10 TEST 15 (the repair of TEST 14) on the website, in all its languages.

SITE is the web root (a local copy). Stops before writing anything if the pages are not the TEST 14 ones."""
import importlib.util, json, pathlib, re, sys
here = pathlib.Path(__file__).resolve().parent
root = pathlib.Path(sys.argv[1]).resolve()
rel = here.parents[2] / 'release/test15'
GH = 'https://github.com/MANCorporation/MAN/releases'
D14, D15 = 'December 27, 2026', 'December 29, 2026'
def read(p): return open(root / p, encoding='utf-8', newline='').read()
def once(s, old, new, n=1):
    if s.count(old) != n: sys.exit(f'the website is not what I expected ({s.count(old)}x, not {n}x): {old[:90]}')
    return s.replace(old, new)
def icon(n):
    u = f'url(icons/{n}-symbolic.svg)'
    if not (root / f'icons/{n}-symbolic.svg').exists(): sys.exit('no icon ' + n)
    return f'<span class="icon" style="-webkit-mask-image:{u};mask-image:{u}" aria-hidden="true"></span>'

tx = {}
for ln in (here / 'tx.txt').read_text().splitlines():
    lang, *v = ln.split('|')
    if len(v) != 2 or 'TEST 14' not in v[1] or lang in tx: sys.exit('tx.txt: ' + lang)
    tx[lang] = v
EN = tx.pop('en')
have = {p.stem for p in (root / 'i18n').glob('*.json') if p.name[0] != '.'} - {'dates'}
if set(tx) != have or len(tx) != 71: sys.exit(f'languages: {set(tx) ^ have}')
row = (f'      <li><div class="row"><span class="tile small" style="--c:var(--tile-green)">{icon("software-update-available")}</span>'
       f'<span class="text"><span class="title">{EN[0]}</span><span class="subtitle">{EN[1]}</span></span></div></li>\n')
LIST = '<ul class="boxed-list">\n'
new = {}

s = read('index.html')
s = once(s, 'MAN 10 TEST 14 is here:', 'MAN 10 TEST 15 is here:')
s = once(s, "What's New in TEST 14", "What's New in TEST 15")
new['index.html'] = once(s, f'New in TEST 14</h2>\n    {LIST}', f'New in TEST 15</h2>\n    {LIST}{row}')

s = read('download.html')
s = s.replace('v10-test14', 'v10-test15').replace('MAN-10-TEST-14', 'MAN-10-TEST-15').replace('MAN 10 TEST 14', 'MAN 10 TEST 15')
s = once(s, D14, D15)
for f in ('MAN-10-TEST-15-amd64.iso', 'MAN-10-TEST-15-apple.iso', 'MAN-10-TEST-15-arm64.iso', 'MAN-10-TEST-15.upd'):
    s, k = re.subn(re.escape(f) + r' · [\d.]+ GB', f'{f} · {(rel / f).stat().st_size / 1e9:.2f} GB', s)
    if k != 1: sys.exit('size not found: ' + f)
if re.search('TEST.14|test14', s): sys.exit('TEST 14 left in download.html')
new['download.html'] = s

s = read('whatsnew.html')
s = once(s, 'Newest: MAN 10 TEST 14.', 'Newest: MAN 10 TEST 15.', 2)
s = once(s, '<h2 class="title-1">MAN 10 TEST 14</h2>', '<h2 class="title-1">MAN 10 TEST 15</h2>')
s = once(s, f'{D14} · <a href="{GH}/tag/v10-test14">', f'{D15} · <a href="{GH}/tag/v10-test15">')
s = once(s, '? TEST 14 arrives by itself', '? TEST 15 arrives by itself')
s = once(s, 'Get TEST 14</a>', 'Get TEST 15</a>')
i = s.index('Get TEST 15</a>'); s = s[:i] + s[i:].replace(LIST, LIST + row, 1)
one_file = 'One file with a whole app in it. A Satchel cannot see your files, and it asks before it uses the internet, the camera or the microphone.'
if one_file not in s: sys.exit('the text about Satchels is gone')
s = once(s, f'Earlier TEST Versions</h2>\n    {LIST}', f'Earlier TEST Versions</h2>\n    {LIST}'
    f'      <li><details><summary class="row">{icon("software-update-available")}<span class="text"><span class="title">MAN 10 TEST 14</span>'
    f'<span class="subtitle">{D14}</span></span>{icon("pan-down")}</summary>\n        <div class="answer"><p>{one_file}</p>'
    f'<p><a href="{GH}/tag/v10-test14">TEST 14 on GitHub</a></p></div></details></li>\n')
new['whatsnew.html'] = s

dates = json.loads(read('i18n/dates.json')); langs = {}
for lang, v in tx.items():
    langs[lang] = json.loads(read(f'i18n/{lang}.json')) | {k.replace('TEST 14', 'TEST {n}'): x.replace('TEST 14', 'TEST {n}') for k, x in zip(EN, v)}
    day = dates[lang][D14]
    for a, b in (('27', '29'), ('২৭', '২৯'), ('२७', '२९'), ('۲۷', '۲۹')):
        if day.count(a) == 1: dates[lang][D15] = day.replace(a, b); break
    else: sys.exit(f'{lang}: date {day}')

for name, s in new.items():
    with open(root / name, 'w', encoding='utf-8', newline='') as f: f.write(s)
spec = importlib.util.spec_from_file_location('translate', root / 'tools/translate.py')
sys.dont_write_bytecode = True
tool = importlib.util.module_from_spec(spec); spec.loader.exec_module(tool)
en = tool.english()
for lang, t in langs.items():
    with open(root / f'i18n/{lang}.json', 'w', encoding='utf-8', newline='') as f:
        f.write(json.dumps({k: t[k] for k in en if k in t}, ensure_ascii=False, indent=1) + '\n')
(root / 'i18n/dates.json').write_text(json.dumps(dates, ensure_ascii=False, indent=1) + '\n')
tool.build()
sys.exit(1 if tool.check() else 0)
