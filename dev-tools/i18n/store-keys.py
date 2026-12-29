#!/usr/bin/env python3
# Every text of the Satchel Store and of the question before a Satchel is removed.
# "store-keys.py" prints those MAN has not translated yet, in the order of tx-store.txt.
import re, sys
from pathlib import Path
ROOT = Path(__file__).resolve().parent.parent.parent
DIRECT = re.compile(r'\b(?:t|fill)\("((?:[^"\\]|\\.)*)"')
# Chosen while running, so not written inside t("…"), and what the user may do about a problem.
MORE = """Remove
Put Back
Move to Trash
Cancel
Social
Creativity
Productivity
Games
Utilities
Development
Installed
Updates
Updates for your apps
Your apps were updated
Change My Stars
Give Stars
Thank you!
Your stars were taken back.
Opening the store…
The Satchel Store cannot be reached.
Check the internet connection and try again.
It does harm
It does not work
It is a copy of another app
It is offensive
Something else
App of the week
For a Good Start
Just for Fun
Make Your Own
The app could not be saved.
The app could not be moved to the Trash.
The download is not the app that was approved.
That was a lot for one day.
The clock of this computer is wrong.""".split('\n')

def keys():
    found = set(MORE)
    for d in ['src/store/shop/src', 'src/satchel/ask/src', 'src/satchel/runtime/src']:
        for f in sorted((ROOT / d).rglob('*.rs')):
            found |= {k.replace('\\"', '"') for k in DIRECT.findall(f.read_text(encoding='utf-8'))}
    return sorted(found, key=lambda k: (k.lower(), k))

if __name__ == '__main__':
    have = (ROOT / 'src/satchel/text/src/texts.txt').read_text(encoding='utf-8').splitlines()[0].removeprefix('en: ').split('|')
    print('\n'.join(k for k in keys() if k not in have))
