#!/usr/bin/env python3
"""update.py SITE: puts MAN 10 TEST 13 on the website, in all its languages.

SITE is the web root (index.html, i18n/, tools/translate.py ...). Changes the English
pages, adds widgets.html and widgets/ (the online gallery of MAN's widgets), adds the
new texts of tx/*.txt to i18n/ and builds every language. Stops before writing
anything if the pages are not the TEST 12 ones it knows."""
import html, importlib.util, json, pathlib, re, shutil, subprocess, sys
here = pathlib.Path(__file__).resolve().parent
repo = here.parents[2]
root = pathlib.Path(sys.argv[1]).resolve()
rel = repo / 'release/test13'
GH = 'https://github.com/MANCorporation/MAN/releases'


def read(p): return open(root / p, encoding='utf-8', newline='').read()
def icon(n):
    u = f'url(icons/{n}-symbolic.svg)'
    return f'<span class="icon" style="-webkit-mask-image:{u};mask-image:{u}" aria-hidden="true"></span>'
def tile(c, n): return f'<span class="tile small" style="--c:var(--tile-{c})">{icon(n)}</span>'
def once(s, old, new, n=1):
    if s.count(old) != n:
        sys.exit(f'the website is not what I expected ({s.count(old)}x, not {n}x): {old[:90]}')
    return s.replace(old, new)
def between(s, a, b, new):
    i = s.index(a) + len(a); return s[:i] + new + s[s.index(b, i):]
def gb(f): return f'{(rel / f).stat().st_size / 1e9:.2f} GB'


EN = (here / 'tx/en.txt').read_text().splitlines()
TAIL = 'Already using MAN 10? TEST {n} arrives by itself through Settings → Updates.'
DESC = 'Every MAN 10 TEST version and what it brings. Newest: MAN 10 TEST {n}.'
BANNER = 'MAN 10 TEST {n} is here: ' + EN[0]
NAMES = EN[20].split('/')
def e(i): return html.escape(EN[i], quote=False)
def n13(s): return s.replace('{n}', '13')
def row(c, ic, title, sub, href=''):
    t = f'{tile(c, ic)}<span class="text"><span class="title">{title}</span><span class="subtitle">{sub}</span></span>'
    return f'      <li><a class="row" href="{href}">{t}{icon("go-next")}</a></li>\n' if href else f'      <li><div class="row">{t}</div></li>\n'
WIDGETS = row('teal', 'application-x-addon', 'Widgets', e(2), 'widgets.html')
QUICK = row('blue', 'view-reveal', e(3), e(4))
COPY = row('purple', 'edit-copy', 'Copy Text', e(5))
KEY = row('slate', 'input-keyboard', e(8), e(9))

new = {}
# Home page
s = read('index.html')
old_banner = "MAN 10 TEST 12 is here: Verse, MAN's own music app, and a small player in the MAN Bar."
s = once(s, old_banner, n13(BANNER))
s = once(s, "What's New in TEST 12", "What's New in TEST 13")
s = once(s, 'New in TEST 12</h2>', 'New in TEST 13</h2>')
s = between(s, 'New in TEST 13</h2>\n    <ul class="boxed-list">\n', '</ul>', WIDGETS + QUICK + COPY + KEY + '    ')
new['index.html'] = s

# Download page
s = read('download.html')
s = s.replace('v10-test12', 'v10-test13').replace('MAN-10-TEST-12', 'MAN-10-TEST-13').replace('MAN 10 TEST 12', 'MAN 10 TEST 13')
s = once(s, 'December 10, 2026', 'December 23, 2026')
for f in ('MAN-10-TEST-13-amd64.iso', 'MAN-10-TEST-13-apple.iso', 'MAN-10-TEST-13-arm64.iso', 'MAN-10-TEST-13.upd'):
    s, k = re.subn(re.escape(f) + r' · [\d.]+ GB', f'{f} · {gb(f)}', s)
    if k != 1: sys.exit('size not found: ' + f)
if 'TEST 12' in s or 'TEST-12' in s: sys.exit('TEST 12 left in download.html')
new['download.html'] = s

# What's New
s = read('whatsnew.html')
s = once(s, "Newest: MAN 10 TEST 12, with Verse, MAN's own music app, and a small player in the MAN Bar.", 'Newest: MAN 10 TEST 13.', 2)
s = once(s, '<h2 class="title-1">MAN 10 TEST 12</h2>', '<h2 class="title-1">MAN 10 TEST 13</h2>')
s = once(s, f'December 10, 2026 · <a href="{GH}/tag/v10-test12">', f'December 23, 2026 · <a href="{GH}/tag/v10-test13">')
s = between(s, 'View on GitHub</a></p>\n', '    <div class="actions"', f'    <p>{EN[1]}</p>\n    <p>{n13(TAIL)}</p>\n')
s = once(s, 'Get TEST 12</a>', 'Get TEST 13</a>')
i = s.index('Get TEST 13</a>')
s = s[:i] + between(s[i:], '<ul class="boxed-list">\n', '    </ul>',
    WIDGETS + QUICK + COPY + row('green', 'security-high', e(6), e(7)) + KEY + row('blue', 'weather-clear', e(10), e(11))
    + row('orange', 'user-trash', e(12), e(13)) + row('red', 'media-view-subtitles', e(14), e(15)))
s = once(s, 'Earlier TEST Versions</h2>\n    <ul class="boxed-list">\n', 'Earlier TEST Versions</h2>\n    <ul class="boxed-list">\n'
    f'      <li><details><summary class="row">{icon("software-update-available")}<span class="text"><span class="title">MAN 10 TEST 12</span>'
    f'<span class="subtitle">December 10, 2026</span></span>{icon("pan-down")}</summary>\n        <div class="answer">'
    "<p>MAN's own music app: songs from YouTube and your own music files, and albums you make.</p>"
    '<p>The song that is playing shows in the bar with its cover. Click it to jump in the song, pause or skip.</p>'
    "<p>Clocks' alarms, timers and stopwatch, and a screen recording, show in the bar too.</p>"
    "<p>MAN's own mouse pointers, also on the login screen.</p>"
    f'<p><a href="{GH}/tag/v10-test12">TEST 12 on GitHub</a></p></div></details></li>\n')
new['whatsnew.html'] = s

# The widgets page: the frame of What's New around its own content
gallery = {json.loads((p / 'widget.json').read_text())['name']: json.loads((p / 'widget.json').read_text())
           for p in (repo / 'src/man-widgets/gallery').iterdir() if p.is_dir()}
rows = ''
for i in range(0, 8, 2):
    g = gallery[NAMES[i]]
    if g['description'] != NAMES[i + 1]: sys.exit('description changed: ' + NAMES[i])
    f = f"widgets/{g['id']}-{g['version']}"
    rows += (f'      <li><div class="row"><img src="{f}.svg" alt="" width="40" height="40"><span class="text"><span class="title">{NAMES[i]}</span>'
             f'<span class="subtitle">{NAMES[i + 1]}</span></span>\n        <span class="suffix"><a class="btn" href="{f}.widget" download>Download</a></span></div></li>\n')
big = icon('application-x-addon').replace('" aria-hidden="true"', ';width:36px;height:36px"')
main = f'''<div class="clamp narrow">
  <div class="statuspage" style="padding-bottom:1rem">
    <span class="tile" style="--c:var(--tile-teal);width:72px;height:72px;border-radius:18px">{big}</span>
    <h1 style="margin-top:1rem">Widgets</h1>
    <p class="desc">{e(16)}</p>
  </div>

  <div class="group">
    <ul class="boxed-list">
{rows}    </ul>
    <p class="caption" style="padding:.6rem .4rem 0">{e(17)}</p>
  </div>

  <div class="group">
    <ul class="boxed-list">
{row('blue', 'starred', e(18), e(19), 'https://github.com/MANCorporation/man-widgets-api')}    </ul>
  </div>
</div>
'''
s = between(s, '<main id="main">\n', '</main>', main)
s = once(s, "What's New — MAN", 'Widgets — MAN', 2)
new['widgets.html'] = once(s, n13(DESC), e(16), 2)

# The tool: links into widgets/ from the language folders
t = read('tools/translate.py')
if '|widgets)/' not in t:
    t = once(t, '(?:css|js|images|icons|video|fonts|data)/', '(?:css|js|images|icons|video|fonts|data|widgets)/')
new['tools/translate.py'] = t

# Translations
langs, tx = {}, {}
for f in sorted((here / 'tx').glob('?.txt')):
    for ln in f.read_text().splitlines():
        if ln.startswith('@'): cur = tx.setdefault(ln[1:], [])
        else: cur.append(ln)
P12 = [k for k in json.loads(read('i18n/cs.json')) if k.startswith('<strong>Music, right in the bar')][0]
D12 = "Every MAN 10 TEST version and what it brings. Newest: MAN 10 TEST {n}, with Verse, MAN's own music app, and a small player in the MAN Bar."
B12 = old_banner.replace('12', '{n}')
TH = 'ใช้ MAN 10 อยู่แล้วหรือ TEST {n} จะมาถึงเองผ่าน การตั้งค่า → การอัปเดต'
own = repo / 'src/man-widgets'
dates = json.loads(read('i18n/dates.json'))
index = {}
for lang, v in tx.items():
    if len(v) != 21: sys.exit(f'{lang}: {len(v)} lines')
    code = lang.replace('-', '_')
    ui = json.loads((own / f'locales/{code}.json').read_text())
    t = json.loads(read(f'i18n/{lang}.json'))
    v = [x.replace('{more}', ui['Get More']) for x in v]
    p = t[P12]
    if lang == 'th': tail = TH
    else: tail = p[[m.end() for m in re.finditer(r'[.।።。։۔]\s*', p[:p.rfind('MAN 10')])][-1]:].strip()
    d = t[D12]; end = d[-1] if d[-1] in '.।።。։۔' else ''
    head = d[:d.index('{n}') + 3]
    if 'Verse' in head: head = head[:head.index(': ') + 2] + 'MAN 10 TEST {n}'
    t |= {EN[i]: v[i] for i in range(1, 20)}
    t |= {'Widgets': ui['Widgets'], 'Copy Text': ui['Copy Text'], TAIL: tail, DESC: head + end,
          BANNER: re.match(r'.*?[:：፦՝]\s*', t[B12])[0] + v[0]}
    names = v[20].split('/')
    if len(names) != 8: sys.exit(f'{lang}: widget names')
    for i in range(0, 8, 2):   # the widget's own translation, when it has one
        g = own / 'gallery' / gallery[NAMES[i]]['id'].split('.')[-1] / f'locales/{code}.json'
        w = json.loads(g.read_text()) if g.exists() else {}
        for k in (i, i + 1): names[k] = w.get(NAMES[k], names[k])
        index.setdefault(gallery[NAMES[i]]['id'], {})[code] = {NAMES[i]: names[i], NAMES[i + 1]: names[i + 1]}
    t |= dict(zip(NAMES, names))
    day = dates[lang]['December 10, 2026']
    for a, b in (('10', '23'), ('১০', '২৩'), ('१०', '२३'), ('۱۰', '۲۳')):
        if day.count(a) == 1:
            dates[lang]['December 23, 2026'] = day.replace(a, b); break
    else: sys.exit(f'{lang}: date {day}')
    langs[lang] = t
if len(langs) != 71: sys.exit('not all languages')

# Everything is known: write.
for name, s in new.items():
    with open(root / name, 'w', encoding='utf-8', newline='') as f: f.write(s)
for i in (here / 'icons').iterdir(): shutil.copyfile(i, root / 'icons' / i.name)
subprocess.run([sys.executable, own / 'gallery/build.py', root / 'widgets'], check=True)
j = json.loads(read('widgets/index.json'))
for w in j['widgets']: w['locales'] = index[w['id']]
(root / 'widgets/index.json').write_text(json.dumps(j, ensure_ascii=False, indent=1))
(root / 'widgets/index.html').write_text('<!DOCTYPE html>\n<html lang="en">\n<head>\n  <meta charset="utf-8">\n  <title>Widgets — MAN</title>\n'
    '  <meta http-equiv="refresh" content="0; url=../widgets.html">\n  <link rel="canonical" href="../widgets.html">\n</head>\n'
    '<body><p><a href="../widgets.html">Widgets</a></p></body>\n</html>\n')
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
