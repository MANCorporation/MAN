#!/usr/bin/env python3
"""update.py SITE: puts MAN 10 TEST 14 on the website, in all its languages.

SITE is the web root (a local copy). Changes the English pages, takes "not out yet" off the
page for developers, adds the texts of tx.txt to i18n/, builds every language and checks.
Stops before writing anything if the pages are not the TEST 13 ones it knows."""
import html, importlib.util, json, pathlib, re, sys
here = pathlib.Path(__file__).resolve().parent
root = pathlib.Path(sys.argv[1]).resolve()
rel = here.parents[2] / 'release/test14'
GH = 'https://github.com/MANCorporation/MAN/releases'
D13, D14 = 'December 23, 2026', 'December 27, 2026'

def read(p): return open(root / p, encoding='utf-8', newline='').read()
def once(s, old, new, n=1):
    if s.count(old) != n: sys.exit(f'the website is not what I expected ({s.count(old)}x, not {n}x): {old[:90]}')
    return s.replace(old, new)
def between(s, a, b, new): i = s.index(a) + len(a); return s[:i] + new + s[s.index(b, i):]
def icon(n):
    u = f'url(icons/{n}-symbolic.svg)'
    if not (root / f'icons/{n}-symbolic.svg').exists(): sys.exit('no icon ' + n)
    return f'<span class="icon" style="-webkit-mask-image:{u};mask-image:{u}" aria-hidden="true"></span>'
def row(lead, title, sub, href=''):
    t = f'{lead}<span class="text"><span class="title">{title}</span><span class="subtitle">{sub}</span></span>'
    return f'      <li><a class="row" href="{href}">{t}{icon("go-next")}</a></li>\n' if href else f'      <li><div class="row">{t}</div></li>\n'
def tile(c, n): return f'<span class="tile small" style="--c:var(--tile-{c})">{icon(n)}</span>'

tx = {}
for ln in (here / 'tx.txt').read_text().splitlines():
    lang, *v = ln.split('|')
    if len(v) != 6 or '{n}' not in v[1] or lang in tx: sys.exit('tx.txt: ' + lang)
    tx[lang] = v
EN = tx.pop('en')
have = {p.stem for p in (root / 'i18n').glob('*.json') if p.name[0] != '.'} - {'dates'}
if set(tx) != have or len(tx) != 71: sys.exit(f'languages: {set(tx) ^ have}')
one_file = 'One file with a whole app in it. A Satchel cannot see your files, and it asks before it uses the internet, the camera or the microphone.'
B13 = 'MAN 10 TEST {n} is here: widgets on your desktop, Quick Look and Copy Text.'
B14 = 'MAN 10 TEST {n} is here: ' + EN[0]
C13 = 'They need MAN 10 TEST {n} or newer, which is not out yet, and a PC with an Intel or AMD processor.'
SATCHELS = row('<img src="images/satchel.png" alt="" width="32" height="32">', 'What Is a Satchel?', one_file, 'developer.html')
rows = SATCHELS + row(tile('green', 'preferences-desktop-locale'), EN[2], EN[3]) + row(tile('blue', 'view-app-grid'), EN[4], EN[5])
new = {}

s = read('index.html')
s = once(s, B13.replace('{n}', '13'), B14.replace('{n}', '14'))
s = once(s, "What's New in TEST 13", "What's New in TEST 14")
s = once(s, 'New in TEST 13</h2>', 'New in TEST 14</h2>')
new['index.html'] = between(s, 'New in TEST 14</h2>\n    <ul class="boxed-list">\n', '    </ul>', rows)

s = read('download.html')
s = s.replace('v10-test13', 'v10-test14').replace('MAN-10-TEST-13', 'MAN-10-TEST-14').replace('MAN 10 TEST 13', 'MAN 10 TEST 14')
s = once(s, D13, D14)
for f in ('MAN-10-TEST-14-amd64.iso', 'MAN-10-TEST-14-apple.iso', 'MAN-10-TEST-14-arm64.iso', 'MAN-10-TEST-14.upd'):
    s, k = re.subn(re.escape(f) + r' · [\d.]+ GB', f'{f} · {(rel / f).stat().st_size / 1e9:.2f} GB', s)
    if k != 1: sys.exit('size not found: ' + f)
if re.search('TEST.13|test13', s): sys.exit('TEST 13 left in download.html')
new['download.html'] = s

s = read('whatsnew.html')
s = once(s, 'Newest: MAN 10 TEST 13.', 'Newest: MAN 10 TEST 14.', 2)
s = once(s, '<h2 class="title-1">MAN 10 TEST 13</h2>', '<h2 class="title-1">MAN 10 TEST 14</h2>')
s = once(s, f'{D13} · <a href="{GH}/tag/v10-test13">', f'{D14} · <a href="{GH}/tag/v10-test14">')
lead = re.search(r'    (<p><strong>A desktop that is yours\.</strong>.*?</p>)\n', s)
s = once(s, lead[0], '')
s = once(s, '? TEST 13 arrives by itself', '? TEST 14 arrives by itself')
s = once(s, 'Get TEST 13</a>', 'Get TEST 14</a>')
i = s.index('Get TEST 14</a>')
old = s[i:s.index('</ul>', i)]
s = s[:i] + between(s[i:], '<ul class="boxed-list">\n', '    </ul>', rows)
subs = {t: x for t, x in re.findall(r'<span class="title">([^<]*)</span><span class="subtitle">([^<]*)</span>', old)}
keep = [subs[t] for t in ('Copy Text', 'Security fixes by themselves', 'Your own shortcut key', 'Subtitles in Marquee')]
s = once(s, 'Earlier TEST Versions</h2>\n    <ul class="boxed-list">\n', 'Earlier TEST Versions</h2>\n    <ul class="boxed-list">\n'
    f'      <li><details><summary class="row">{icon("software-update-available")}<span class="text"><span class="title">MAN 10 TEST 13</span>'
    f'<span class="subtitle">{D13}</span></span>{icon("pan-down")}</summary>\n        <div class="answer">{lead[1]}'
    + ''.join(f'<p>{x}</p>' for x in keep)
    + f'<p><a href="widgets.html">Widgets</a></p><p><a href="{GH}/tag/v10-test13">TEST 13 on GitHub</a></p></div></details></li>\n')
new['whatsnew.html'] = s

new['developer.html'] = once(read('developer.html'), C13.replace('{n}', '14'), EN[1].replace('{n}', '14'))

# Translations
dates = json.loads(read('i18n/dates.json')); langs = {}
for lang, v in tx.items():
    t = json.loads(read(f'i18n/{lang}.json'))
    if one_file not in t or 'What Is a Satchel?' not in t: sys.exit('text missing: ' + lang)
    m = re.match(r'.*?\{n\}.*?[:：፦՝]\s*', t[B13])
    # Japanese and Korean put the name of the new thing last, the rest after the colon: same for all
    if not m: sys.exit(f'{lang}: banner {t[B13]}')
    langs[lang] = t | {B14: m[0] + v[0]} | dict(zip(EN[1:], v[1:]))
    day = dates[lang][D13]
    for a, b in (('23', '27'), ('২৩', '২৭'), ('२३', '२७'), ('۲۳', '۲۷')):
        if day.count(a) == 1: dates[lang][D14] = day.replace(a, b); break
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
