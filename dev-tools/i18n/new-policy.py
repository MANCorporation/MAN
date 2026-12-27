#!/usr/bin/env python3
# Names of automatic snapshots (man-installer/po) and the password questions of
# MAN's own polkit actions (written into the .policy files as xml:lang), from
# tx-policy.txt ("lang: daily|fresh|p0|...|p8").
import re, sys
from pathlib import Path
from xml.sax.saxutils import escape
HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
PO = ROOT / 'man-installer/po'
sys.path.insert(0, str(PO))
from extract import messages, write_po
src = (PO / 'build-mo.py').read_text(encoding='utf-8').split('if __name__')[0]
g = {'__file__': str(PO / 'build-mo.py'), '__name__': 'tool'}
exec(compile(src, 'build-mo.py', 'exec'), g)
NAMES = ['Daily snapshot', 'Fresh installation']
P, A = 'man-installer/data/polkit/', 'dev-tools/apple/root/usr/share/polkit-1/actions/'
POLICY = [('Authentication is required to install an app', P + 'com.man.apps.policy'),
          ('Authentication is required to uninstall apps or change app runtimes', P + 'com.man.apps.policy'),
          ('Authentication is required to change the sandbox of an app', P + 'com.man.flatpak.policy'),
          ('Authentication is required to install MAN or to manage system snapshots', P + 'com.man.system.policy'),
          ('Authentication is required to run a Windows program that MAN flagged as malware', P + 'com.man.windows.policy'),
          ('Authentication is required to download and install a printer driver', 'man-installer/data/printers/com.man.printers.policy'),
          ('Authentication is required to change security updates', 'src/man-security-updates/com.man.security-updates.policy'),
          ('Choosing which system the Mac starts needs permission', A + 'com.man.apple-boot.policy'),
          ('Deleting macOS from this Mac needs your password', A + 'com.man.apple-delete-macos.policy')]
msgs = messages()
if [k for k in NAMES if k not in msgs]:
    sys.exit('names are not in the code')
tx = {}
for l in (HERE / 'tx-policy.txt').read_text(encoding='utf-8').splitlines():
    if l.strip():
        lang, _, rest = l.partition(': ')
        parts = [p.strip() for p in rest.split('|')]
        if len(parts) != len(NAMES) + len(POLICY) or not all(parts):
            sys.exit(f'{lang}: {len(parts)} strings')
        if lang in tx:
            sys.exit(f'{lang} twice')
        tx[lang] = parts
want = {p.stem for p in PO.glob('*.po') if p.stem != '--help'}
if set(tx) != want:
    sys.exit(f'languages differ: {set(tx) ^ want}')
for lang, parts in tx.items():
    t = dict(g['read_po'](PO / f'{lang}.po'))
    t.update(zip(NAMES, parts))
    lost = [m for m in msgs if not t.get(m)]
    if lost:
        sys.exit(f'{lang}: untranslated {lost[:3]}')
    write_po(str(PO / f'{lang}.po'), msgs, t, lang)
write_po(str(PO / 'man-installer.pot'), msgs)
for i, (text, name) in enumerate(POLICY):
    f = ROOT / name
    s = f.read_text(encoding='utf-8')
    m = re.search(r'([ \t]*)<message>' + re.escape(text) + r'</message>\n((?:[ \t]*<message xml:lang=.*\n)*)', s)
    if not m:
        sys.exit(f'{name}: no message {text}')
    out = f'{m[1]}<message>{text}</message>\n'
    for lang in sorted(tx):
        t = escape(tx[lang][len(NAMES) + i])
        # polkit asks for the full locale, then only for the language.
        for tag in ([lang, lang + '.UTF-8'] if '_' in lang else [lang]) + (['zh'] if lang == 'zh_CN' else []):
            out += f'{m[1]}<message xml:lang="{tag}">{t}</message>\n'
    f.write_text(s[:m.start()] + out + s[m.end():], encoding='utf-8')
print(len(tx), 'languages,', len(msgs), 'messages,', len(POLICY), 'password questions')
