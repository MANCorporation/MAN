#!/usr/bin/env python3
"""update.py SITE: adds the page for developers to the website, in all its languages.

SITE is the web root (a local copy). Adds developer.html with the Satchel SDK and Atelier,
a link to it on every page, its pictures and the texts of tx/*.txt, then builds and checks."""
import html, importlib.util, json, pathlib, re, shutil, sys
here = pathlib.Path(__file__).resolve().parent
root = pathlib.Path(sys.argv[1]).resolve()
GH = 'https://github.com/MANCorporation'
EN = (here / 'tx/en.txt').read_text().splitlines()
TEST = '14'   # the first MAN that opens Satchels


def read(p): return open(root / p, encoding='utf-8', newline='').read()
def once(s, old, new, n=1):
    if s.count(old) != n: sys.exit(f'the website is not what I expected ({s.count(old)}x, not {n}x): {old[:90]}')
    return s.replace(old, new)
def between(s, a, b, new): i = s.index(a) + len(a); return s[:i] + new + s[s.index(b, i):]
def e(i): return html.escape(EN[i].replace('{n}', TEST), quote=False)
def icon(n):
    u = f'url(icons/{n}-symbolic.svg)'
    return f'<span class="icon" style="-webkit-mask-image:{u};mask-image:{u}" aria-hidden="true"></span>'
def tile(c, n): return f'<span class="tile small" style="--c:var(--tile-{c})">{icon(n)}</span>'
def text(t, s): return f'<span class="text"><span class="title">{t}</span><span class="subtitle">{s}</span></span>'
def row(lead, t, s): return f'      <li><div class="row">{lead}{text(t, s)}</div></li>\n'
def link(lead, t, s, href): return f'      <li><a class="row" href="{href}">{lead}{text(t, s) if s else f"""<span class="text"><span class="title">{t}</span></span>"""}{icon("go-next")}</a></li>\n'


if (root / 'developer.html').exists(): sys.exit('the page is already there')
w = read('widgets.html')
github = once(w, '<li><a class="row" href="https://github.com/MANCorporation/man-widgets-api">', '@@').split('@@')[1].split('</li>')[0]
own_widget = '      <li><a class="row" href="widgets.html">' + github + '</li>\n'
def download(url): return f'<span class="suffix"><a class="btn suggested" href="{url}">Download</a></span>'
def product(img, name, about, url):
    return (f'      <li><div class="row"><img src="images/{img}" alt="" width="56" height="56">{text(name, about)}\n        {download(url)}</div></li>\n')
main = f'''<div class="clamp narrow">
  <div class="statuspage" style="padding-bottom:1rem">
    <h1>{e(0)}</h1>
    <p class="desc">{e(1)}</p>
  </div>

  <div class="group">
    <ul class="boxed-list">
{product('satchel.png', 'Satchel SDK', e(4), GH + '/satchel-sdk/releases/latest/download/satchel-sdk_amd64.deb')}{link(tile('slate', 'help-about'), e(5), '', GH + '/satchel-sdk#readme')}    </ul>
  </div>

  <div class="group">
    <ul class="boxed-list">
{product('atelier.png', 'Atelier', e(6), GH + '/atelier/releases/latest/download/Atelier.satch')}    </ul>
    <p class="caption" style="padding:.6rem .4rem 0">{e(7)}</p>
  </div>
  <div class="card screenshot group"><img src="images/atelier-window.webp" alt="{html.escape(EN[12])}" width="1024" height="726" loading="lazy" style="height:auto"></div>

  <div class="group">
    <h2 class="title-2">{e(8)}</h2>
    <ul class="boxed-list">
{''.join(f'      <li><div class="row"><span class="tile small" style="--c:var(--tile-blue)" aria-hidden="true">{i + 1}</span><span class="text"><span class="title" style="font-weight:400">{e(9 + i)}</span></span></div></li>' + chr(10) for i in range(3))}    </ul>
  </div>

  <div class="group">
    <ul class="boxed-list">
{row(tile('green', 'security-high'), e(2), e(3))}{own_widget}    </ul>
  </div>
</div>
'''
s = between(w, '<main id="main">\n', '</main>', main)
s = once(s, 'Widgets — MAN', EN[0] + ' — MAN', 2)
s = once(s, re.search(r'<meta name="description" content="([^"]*)"', s)[1], EN[1], 2).replace('/widgets.html">', '/developer.html">')
# The menu of languages leads to this page in the other languages.
s = re.sub(r'(<a href="(?:[a-zA-Z-]+/)?)widgets\.html(" lang=)', r'\1developer.html\2', s)
new = {'developer.html': s}
ICON = icon('application-x-executable')
for p in [*root.glob('*.html'), root / 'developer.html']:
    if p.name == 'releases.html' or p.name[0] == '.': continue
    s = new.get(p.name) or read(p.name)
    here_now = ' aria-current="page"' if p.name == 'developer.html' else ''
    if here_now: s = s.replace('<a href="whatsnew.html" aria-current="page">', '<a href="whatsnew.html">')
    head, rest = s.split('</nav>', 1)
    if 'viewswitcher' not in head: sys.exit('no navigation in ' + p.name)
    a = f'<a href="developer.html"{here_now}>{ICON}<span>{EN[0]}</span></a>'
    i = head.rindex('<a href="help.html"')
    s = head[:i] + a + head[i:] + '</nav>' + rest
    new[p.name] = once(s, '<a href="apps.html">Apps</a><a href="help.html">Questions</a>', f'<a href="apps.html">Apps</a><a href="developer.html">{EN[0]}</a><a href="help.html">Questions</a>')

# The end of the page about apps
s = new['apps.html']
i = s.rindex('      </ul>\n', 0, s.index('</main>'))
new['apps.html'] = s[:i] + '  ' + link(tile('blue', 'application-x-executable'), e(0), e(1), 'developer.html') + s[i:]

# Phones: the arrow of a row that is a link stays beside its text.
css = read('css/adwaita.css')
new['css/adwaita.css'] = once(css, '  .row { flex-wrap: wrap; }\n', '  .row { flex-wrap: wrap; }\n  a.row { flex-wrap: nowrap; }\n')
# One more page in the bar at the top: room for it in languages with longer words.
LONG = ', '.join(f':lang({c})' for c in 'am be bg bn ca el eo es eu fr gl gu hi hu hy id ka kk kn mk ml mr ms ne nl pa pt pt-BR ru si sq sr ta te th tr uk uz'.split())
SMALL = """:root%s .viewswitcher a > .icon, :root%s #langbtn > span:last-child { display: none; }
:root%s .hb-end a.btn > span:last-child { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%%); }
"""
new['css/adwaita.css'] += '\n' + SMALL % ((f':is({LONG})',) * 3) + '@media (max-width: 1500px) {\n' + SMALL % ((':not(:lang(en))',) * 3) + """}
@media (max-width: 1200px) { :root:not(:lang(en)) .viewswitcher a { padding-inline: .5rem; } :root:lang(ta) .viewswitcher a { font-size: .74rem; padding-inline: .2rem; } }
"""
v = int(re.search(r'adwaita\.css\?v=(\d+)', w)[1])
for n in new:
    if n.endswith('.html'): new[n] = once(new[n], f'adwaita.css?v={v}', f'adwaita.css?v={v + 1}')

tx = {}
for f in (here / 'tx/a.txt', here / 'tx/b.txt'):
    for ln in f.read_text().splitlines():
        if ln.startswith('@'): cur = tx.setdefault(ln[1:], [])
        else: cur.append(ln)
have = {p.stem for p in (root / 'i18n').glob('*.json')} - {'dates'}
if set(tx) != have or any(len(v) != len(EN) for v in tx.values()): sys.exit(f'languages: {set(tx) ^ have}')

for name, s in new.items():
    with open(root / name, 'w', encoding='utf-8', newline='') as f: f.write(s)
for i in (here / 'images').iterdir(): shutil.copyfile(i, root / 'images' / i.name)
spec = importlib.util.spec_from_file_location('translate', root / 'tools/translate.py')
sys.dont_write_bytecode = True
tool = importlib.util.module_from_spec(spec); spec.loader.exec_module(tool)
en = tool.english()
for lang, v in tx.items():
    t = json.loads(read(f'i18n/{lang}.json')) | dict(zip(EN, v)) | {'Satchel SDK': 'Satchel SDK', 'Atelier': 'Atelier'}
    with open(root / f'i18n/{lang}.json', 'w', encoding='utf-8', newline='') as f:
        f.write(json.dumps({k: t[k] for k in en if k in t}, ensure_ascii=False, indent=1) + '\n')
tool.build()
sys.exit(1 if tool.check() else 0)
