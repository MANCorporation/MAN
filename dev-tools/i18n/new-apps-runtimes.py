#!/usr/bin/env python3
# Settings → Apps (Uninstall) and App Runtimes: adds the new strings to src/man-settings-po/LANG.po from
# tx-apps-*.txt ("lang: s0|s1|...", in the order of KEYS). Buttons get their mnemonic
# underscore here, at the start of the translation.
import re, sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
PO = HERE.parent.parent / 'src/man-settings-po'
sys.path.insert(0, str(PO))
import tool

KEYS = ['Checking…',
        'Flatpak · %s · only for you',
        'Flatpak · %s · for all users',
        'AppImage · %s',
        '.deb package · %s · part of MAN, so it can’t be uninstalled',
        '.deb package · %s',
        'MAN can’t tell how this app was installed, so it can’t be uninstalled here',
        'Uninstall “%s”?',
        '“%s” will be removed from your account.',
        '“%s” will be removed for all users of this computer.',
        'These packages are removed with it: %s',
        'Files you made with the app are kept.',
        '_Uninstall',
        '“%s” could not be uninstalled.',
        '“%s” was uninstalled.',
        'Uninstall',
        'Installed As',
        '_Uninstall…',
        'Flatpak',
        'AppImage',
        '.deb package',
        'only for you',
        'for all users',
        'Used by: %s',
        'Add-on that other runtimes and apps use',
        'Not used by any app',
        'Removing runtimes is not recommended. Flatpak apps need them to run.',
        'These apps will stop working: %s.',
        'No app uses it directly, but other runtimes or apps may still need it, and they can stop working.',
        'Only remove it if you know it is not needed.',
        '“%s” could not be removed.',
        'The runtimes could not be updated. Check your internet connection.',
        '“%s” was removed.',
        '“%s” was updated.',
        'All runtimes are up to date.',
        'The runtimes could not be changed.',
        'No runtimes are installed',
        'Could not check for updates',
        'All runtimes are up to date',
        'Updates available: %u',
        '_Update',
        'Checking for updates…',
        'Loading…',
        'App Runtimes',
        'Runtimes are shared parts that Flatpak apps need to run, like the GNOME platform, graphics drivers and video codecs. Keep them up to date so your apps stay safe and work well.',
        'Update _All',
        'Flatpak Runtimes',
        'Update or remove the shared parts that Flatpak apps need']

msgs = tool.msgs()
missing = [k for k in KEYS if k not in msgs]
if missing:
    sys.exit(f'not in code: {missing}')
done = 0
for f in sorted(HERE.glob('tx-apps-*.txt')):
    for ln in f.read_text(encoding='utf-8').splitlines():
        if not ln.strip():
            continue
        lang, _, rest = ln.partition(': ')
        parts = rest.split('|')
        if len(parts) != len(KEYS) or not all(p.strip() for p in parts):
            sys.exit(f'{lang}: {len(parts)} strings')
        tx = tool.read_po(PO / f'{lang}.po')
        for k, t in zip(KEYS, parts):
            if re.findall(r'%[a-z]', k) != re.findall(r'%[a-z]', t):
                sys.exit(f'{lang}: format in {t}')
            tx[k] = '_' + t if '_' in k else t
        lost = [m for m in msgs if m not in tx]
        if lost:
            sys.exit(f'{lang}: untranslated {lost[:3]}')
        tool.write_po(PO / f'{lang}.po', msgs, tx, lang)
        done += 1
print(done, 'languages,', len(msgs), 'messages')
