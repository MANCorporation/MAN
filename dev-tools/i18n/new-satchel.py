#!/usr/bin/env python3
# What MAN says about Satchels, from tx-satchel-*.txt ("lang: s0|s1|...", in the order of KEYS):
# src/satchel/text/src/texts.txt (question windows, notifications) and the new strings of
# Settings → Apps → a Satchel in src/man-settings-po/LANG.po. Words MAN has already
# translated elsewhere are taken from there.
import json, re, sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
PO = ROOT / 'src/man-settings-po'
sys.path.insert(0, str(PO))
import tool

KEYS = ["Allow “{n}” to use the internet?", "Allow “{n}” to send notifications?", "Allow “{n}” to use the microphone?", "Allow “{n}” to use the camera?", "Allow “{n}” to react to its own keys everywhere?", "Allow “{n}” to make and run apps?", "The app says: “{t}”", "You can change this later in Settings.", "It gets the folder Atelier in your home folder and sees no other files of yours. Every app you make runs in its own sandbox.", "Allow", "Don’t Allow", "Add “{n}” to your Satchels?", "Version {v}", "It asks for nothing.", "It may ask for: {l}", "Made and signed by MAN Corporation.", "It says it was made by {d}. MAN cannot check this.", "It runs in a sandbox and cannot see your files.", "It runs in a sandbox and sees only the folder Atelier.", "Open “{n}” for the first time?", "Open", "Developer key: {k}", "“{n}” wants to open a web page", "It opens in your browser.", "Save from “{n}”", "Choose a file for “{n}”", "{n} is ready", "You can open it from the launcher.", "{n} was updated", "{n} was removed", "Its data was kept.", "{n} could not be added", "This Satchel cannot be opened", "The app could not be opened", "This Satchel is damaged or was changed.", "Download it again from its developer.", "This is not a Satchel, or it was made for a newer MAN.", "Update MAN, or download the app again.", "This app was not made for this computer's processor.", "This app comes from a different developer than the one you had.", "Only use it if you trust the new developer.", "Notifications", "Microphone", "Keyboard Shortcuts", "Move to Trash"]
SETTINGS = ["Internet", "Notifications", "Microphone", "Camera", "Keyboard Shortcuts", "MAN Bar", "Move to Trash"]
# Internet and Making Apps come from the website's words.
WORDS = json.loads((HERE / 'satchel-words.json').read_text(encoding='utf-8'))

msgs = tool.msgs()
if missing := [k for k in SETTINGS if k not in msgs]:
    sys.exit(f'not in code: {missing}')
# The Satchel Store's texts (tx-store-*.txt, the first line names them), and its words that MAN's
# programs, Settings or Widgets have already.
STORE = {}
for f in sorted(HERE.glob('tx-store-*.txt')):
    for ln in f.read_text(encoding='utf-8').splitlines():
        lang, _, rest = ln.partition(': ')
        STORE[lang] = rest.split('|')
OWN = STORE.pop('en')
PUT_BACK = dict(p.split("=") for p in (HERE / "tx-putback.txt").read_text(encoding="utf-8").strip().split("|"))
FOUND = ["Remove", "Apps", "Creativity", "Games", "Installed", "Nothing here yet", "Search", "Size", "Social", "Try Again", "Updates", "Utilities", "Version", "Website", "What’s New"]
keys = KEYS + ["Add", "Cancel", "Camera", "Internet", "Making Apps"]
keys += [k for k in FOUND + ["Put Back"] + OWN if k not in keys]
out = {'en': keys}
for f in sorted(HERE.glob('tx-satchel-*.txt')):
    for ln in f.read_text(encoding='utf-8').splitlines():
        lang, _, rest = ln.partition(': ')
        t = dict(zip(KEYS, rest.split('|'), strict=True))
        po, widgets = tool.read_po(PO / f'{lang}.po'), json.loads((ROOT / f'src/man-widgets/locales/{lang}.json').read_text(encoding='utf-8'))
        t |= {"Add": widgets["Add"], "Cancel": widgets["Cancel"], "Camera": po["Camera"], **WORDS[lang]}
        installer = tool.read_po(ROOT / f'man-installer/po/{lang}.po')
        t |= {k: widgets.get(k) or po.get(k) or installer[k] for k in FOUND} | {"Put Back": PUT_BACK[lang]} | dict(zip(OWN, STORE[lang], strict=True))
        out[lang] = [t[k] for k in keys]
        po |= {k: t[k] for k in SETTINGS if k in t}
        if lost := [m for m in msgs if m not in po]:
            sys.exit(f'{lang}: untranslated {lost[:3]}')
        tool.write_po(PO / f'{lang}.po', msgs, po, lang)
(ROOT / 'src/satchel/text/src/texts.txt').write_text(''.join(f'{l}: {"|".join(t)}\n' for l, t in out.items()), encoding='utf-8')
print(len(out) - 1, 'languages,', len(keys), 'texts,', len(msgs), 'messages in Settings')
