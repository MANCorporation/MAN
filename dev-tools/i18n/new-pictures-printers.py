#!/usr/bin/env python3
# Profile pictures + printer drivers (Settings man11, man-installer 3.20.0):
# adds the new strings to src/man-settings-po/LANG.po and MAN Setup's ones to
# man-installer/po/LANG.po, from tx-pp-*.txt ("lang: s0|s1|...", in the order
# of KEYS; "\n" = new line). "_Save" gets its mnemonic underscore here.
import re, sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SPO = ROOT / 'src/man-settings-po'
IPO = ROOT / 'man-installer/po'
sys.path.insert(0, str(SPO))
import tool
sys.path.insert(0, str(IPO))
from extract import messages, write_po

KEYS = [
    "More Emoji…", "Letters", "Blue", "Teal", "Green", "Yellow", "Orange", "Red", "Pink", "Purple", "Brown", "Slate",
    "Use a photo from your computer.", "Choose a Photo…",
    "Drag the circle to choose the part of the photo to use. Drag a corner to change its size.",
    "Choose Another Photo…", "The camera could not be started.", "Try Again", "Take Photo", "Profile Picture", "_Save",
    "Pictures", "Emoji", "Initials", "Photo", "Camera",
    "The Printer Driver Could Not Be Downloaded", "Check the internet connection, then add the printer again.",
    "The Printer Driver Could Not Be Installed", "A general driver is used instead.",
    "Downloading the driver for %s…", "Installing Printer Driver", "Setting Up {printer}",
    "Downloading and installing the driver…", "Connect to the internet to download the printer driver.",
    "{printer} Could Not Be Set Up", "MAN found no driver for this printer.", "Open Settings > Printers to add it.",
    "{printer} Is Ready", "You can print now.", "Choose a Profile Picture",
]
SETTINGS_KEYS = KEYS[:-1]
# MAN Setup: these, plus "Background" taken from Settings' catalog.
SETUP_KEYS = ["Profile Picture", "Pictures", "Emoji", "Initials", "Photo", "Letters", "Choose a Photo…",
              "Use a photo from your computer.", "Choose a Profile Picture"]

smsgs = tool.msgs()
missing = [k for k in SETTINGS_KEYS if k not in smsgs]
imsgs = messages()
missing += [k for k in SETUP_KEYS + ["Background"] if k not in imsgs]
if missing:
    sys.exit(f'not in code: {missing}')
src = (IPO / 'build-mo.py').read_text(encoding='utf-8').split('if __name__')[0]
g = {'__file__': str(IPO / 'build-mo.py'), '__name__': 'tool'}
exec(compile(src, 'build-mo.py', 'exec'), g)

ph = lambda s: sorted(re.findall(r'%[a-z]|\{[a-z_]+\}', s))
done = 0
for f in sorted(HERE.glob('tx-pp-*.txt')):
    for ln in f.read_text(encoding='utf-8').splitlines():
        if not ln.strip():
            continue
        lang, _, rest = ln.partition(': ')
        parts = [p.strip().replace('\\n', '\n') for p in rest.split('|')]
        if len(parts) != len(KEYS) or not all(parts):
            sys.exit(f'{f.name} {lang}: {len(parts)} strings, want {len(KEYS)}')
        tr = {}
        for k, t in zip(KEYS, parts):
            if ph(k) != ph(t):
                sys.exit(f'{lang}: placeholders in {t!r} for {k!r}')
            tr[k] = ('_' + t.lstrip('_')) if k.startswith('_') else t
        stx = tool.read_po(SPO / f'{lang}.po')
        stx.update({k: tr[k] for k in SETTINGS_KEYS})
        lost = [m for m in smsgs if m not in stx]
        if lost:
            sys.exit(f'{lang}: untranslated in Settings {lost[:3]}')
        tool.write_po(SPO / f'{lang}.po', smsgs, stx, lang)
        itx = dict(g['read_po'](IPO / f'{lang}.po'))
        itx.update({k: tr[k] for k in SETUP_KEYS})
        itx['Background'] = stx.get('Background', 'Background')
        lost = [m for m in imsgs if m not in itx]
        if lost:
            sys.exit(f'{lang}: untranslated in MAN apps {lost[:3]}')
        write_po(str(IPO / f'{lang}.po'), imsgs, itx, lang)
        done += 1
print(done, 'languages;', len(smsgs), 'Settings messages,', len(imsgs), 'MAN app messages')
