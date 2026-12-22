#!/usr/bin/env python3
"""build.py SOURCES OUT.deb: MAN's Dock (its own, man-dock/), and Blur and Window Tiling from their upstream sources.

SOURCES holds the checkouts at the commits in UPSTREAM (see README.md). Each one stays
under its GPL: the COPYING text and every file's leading copyright comment are kept,
and README.md + the package's copyright file name the projects and these changes.
Everything else becomes part of MAN: uuids, settings, D-Bus names, what the user can read.
"""
import json, os, re, shutil, struct, subprocess, sys, tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
SRC, OUT = Path(sys.argv[1]), Path(sys.argv[2])
VERSION = '1.16'
BLUR_RADIUS = 60
HOST = Path(os.environ.get('HOSTBIN', HERE.parent.parent / 'tools/hostbin/root'))

UPSTREAM = {
    'blur': ('blur-my-shell', 'https://github.com/aunetx/blur-my-shell', '309ebdca21', 'GPL-3'),
    'tiling': ('tilingshell', 'https://github.com/domferr/tilingshell', '18.0 (5c3c052cf0)', 'GPL-3'),
}

RENAMES = {
    'blur': [
        ('blur-my-shell@aunetx', 'man-blur@man.invalid'),
        ('org.gnome.shell.extensions.blur-my-shell', 'com.man.desktop.blur'),
        ('/org/gnome/shell/extensions/blur-my-shell/', '/com/man/desktop/blur/'),
        ('dev.aunetx.BlurMyShell', 'com.man.Desktop.Blur'), ('/dev/aunetx/BlurMyShell', '/com/man/Desktop/Blur'),
        ('Blur my Shell', 'MAN Blur'), ('Blur My Shell', 'MAN Blur'), ('BlurMyShell', 'ManBlur'), ('blur-my-shell', 'man-blur'), ('blur_my_shell', 'man_blur'), ('bms-', 'man-blur-'), ('_bms_', '_man_blur_'),
        ('Dash to Dock', 'Dock'), ('DASH TO DOCK', 'DOCK'), ('dash to dock', 'dock'), ('dash_to_dock', 'man_dock'), ('DASH_TO_DOCK', 'MAN_DOCK'), ('DashToDock', 'ManDock'),
        ('dashtodock', 'mandock'), ('dash-to-dock', 'man-dock'),
    ],
    'tiling': [
        ('tilingshell@ferrarodomenico.com', 'man-tiling@man.invalid'),
        ('org.gnome.shell.extensions.tilingshell', 'com.man.desktop.tiling'),
        ('/org/gnome/shell/extensions/tilingshell/', '/com/man/desktop/tiling/'),
        ('/org/gnome/Shell/Extensions/tilingshell', '/com/man/desktop/tiling'),
        ('Tiling Shell', 'Window Tiling'), ('tilingshell', 'man-tiling'), ('TilingShell', 'ManTiling'), ('tilingShell', 'manTiling'),
    ],
}
TEXT = {'.js', '.css', '.scss', '.xml', '.json'}
PREFS_JS = "\n    // MAN: the settings live in the Settings app.\n    openPreferences() {\n        Gio.Subprocess.new(['gnome-control-center', '%s'], Gio.SubprocessFlags.NONE);\n    }\n"


def rename(text, rules):
    """Apply rules, leaving a file's leading comment (its copyright notice) as it is."""
    m = re.match(r'\s*(/\*.*?\*/\s*|(//[^\n]*\n\s*)+)', text, re.S)
    head = m.group(0) if m and re.search(r'copyright|license|gnu', m.group(0), re.I) else ''
    body = text[len(head):]
    for a, b in rules:
        body = body.replace(a, b)
    return head + body


def rename_tree(root, rules):
    for f in root.rglob('*'):
        if f.is_file() and f.suffix in TEXT:
            f.write_text(rename(f.read_text(encoding='utf-8'), rules), encoding='utf-8')


def sub(path, old, new):
    s = path.read_text(encoding='utf-8')
    assert old in s, f'{path}: {old!r} not found'
    path.write_text(s.replace(old, new), encoding='utf-8')


def add_prefs(extension_js, panel):
    """Give the extension class an openPreferences that opens Settings."""
    s = extension_js.read_text(encoding='utf-8')
    m = re.search(r'class \w+ extends (?:\w+\.)?Extension \{\n', s)
    assert m, extension_js
    s = s[:m.end()] + PREFS_JS % panel + s[m.end():]
    if not re.search(r"\bGio\b[^\n]*from", s):
        s = "import Gio from 'gi://Gio';\n" + s
    extension_js.write_text(s, encoding='utf-8')


def po_to_mo(po, mo):
    """A small msgfmt: plain msgid/msgstr pairs only (the Shell side uses no others here)."""
    pairs, cur, key = {}, {'msgid': '', 'msgstr': ''}, None
    def flush():
        if cur['msgid'] and cur['msgstr']:
            pairs[cur['msgid']] = cur['msgstr']
    unq = lambda l: bytes(l[1:-1], 'utf-8').decode('unicode_escape').encode('latin-1').decode('utf-8')
    for line in po.read_text(encoding='utf-8').splitlines():
        line = line.strip()
        if line.startswith('msgid '):
            flush(); cur = {'msgid': '', 'msgstr': ''}; key = 'msgid'; line = line[6:]
        elif line.startswith('msgstr '):
            key = 'msgstr'; line = line[7:]
        elif line.startswith(('msgid_plural', 'msgstr[', 'msgctxt')) :
            key = None; continue
        if line.startswith('"') and key:
            cur[key] += unq(line)
    flush()
    items = sorted((k.encode(), v.encode()) for k, v in pairs.items())
    keys, vals = b'', b''
    n = len(items); off = []; 
    for k, v in items:
        off.append((len(k), len(keys), len(v), len(vals)))
        keys += k + b'\0'; vals += v + b'\0'
    start = 28 + n * 16
    table = b''.join(struct.pack('<II', a, start + b) for a, b, _, _ in off)
    table += b''.join(struct.pack('<II', c, start + len(keys) + d) for _, _, c, d in off)
    mo.parent.mkdir(parents=True, exist_ok=True)
    mo.write_bytes(struct.pack('<7I', 0x950412de, 0, n, 28, 28 + n * 8, 0, 0) + table + keys + vals)


def metadata(path, uuid, name, description, schema, domain):
    d = {'uuid': uuid, 'name': name, 'description': description, 'shell-version': ['51'], 'settings-schema': schema, 'gettext-domain': domain}
    old = json.loads(path.read_text()) if path.exists() else {}
    if 'session-modes' in old:
        d['session-modes'] = old['session-modes']
    path.write_text(json.dumps(d, indent=2) + '\n')


def build_blur(stage, schemas):
    src = SRC / 'blur-my-shell'
    d = stage / 'man-blur@man.invalid'
    shutil.copytree(src / 'src', d)
    shutil.rmtree(d / 'preferences')
    (d / 'prefs.js').unlink()
    shutil.rmtree(d / 'styles')
    order = re.search(r'STYLESHEETS = (.*?)\n\n', (src / 'Makefile').read_text(), re.S).group(1)
    css = ''.join((src / s).read_text() for s in order.replace('\\\n', ' ').split())
    (d / 'stylesheet.css').write_text(css)
    shutil.copy(src / 'LICENSE', d / 'COPYING')
    shutil.copy(src / 'metadata.json', d / 'metadata.json')
    rename_tree(d, RENAMES['blur'])
    (d / 'components/dock/dash_to_dock.js').rename(d / 'components/dock/man_dock.js')
    metadata(d / 'metadata.json', 'man-blur@man.invalid', 'MAN Blur', "MAN's blur effects.", 'com.man.desktop.blur', 'man-blur')
    x = schemas / 'com.man.desktop.blur.gschema.xml'
    text = rename((src / 'schemas/org.gnome.shell.extensions.blur-my-shell.gschema.xml').read_text(), RENAMES['blur'])
    # MAN: a stronger blur by default, in light and dark.
    for pipeline in ('pipeline_default', 'pipeline_default_light'):
        text, n = re.subn(r"('%s': \{.*?'unscaled_radius': <)30(>)" % pipeline, r'\g<1>%d\2' % BLUR_RADIUS, text, count=1, flags=re.S)
        assert n == 1, pipeline
    # MAN Glass: its two looks (used only while glass is on). Surfaces of the desktop:
    # liquid glass like rust-glass draws it (a light frost; edge refraction with colour
    # dispersion, red bending more than blue; a fresnel rim and specular glare lit from
    # the upper left; colourful things under the edge light it up; an inner shadow). App windows: a bright,
    # slightly more colourful frost.
    man_pipelines = '''
                    'pipeline_man_glass': {
                        'name': <'MAN Glass'>,
                        'effects': <[
                            <{
                                'type': <'luminosity'>,
                                'id': <'effect_man_glass_luminosity'>,
                                'params': <{
                                    'saturation_multiplicator': <1.25>
                                }>
                            }>,
                            <{
                                'type': <'refraction'>,
                                'id': <'effect_man_glass_refraction'>,
                                'params': <{
                                    'blur_radius': <14.0>,
                                    'tint': <0.0>,
                                    'strength': <1.0>,
                                    'edge_size': <28.0>,
                                    'rgb_fringing': <0.45>,
                                    'gloss': <1.0>,
                                    'fresnel_angle': <-35.0>,
                                    'fresnel_width': <2.0>,
                                    'specular_strength': <0.35>,
                                    'edge_glow': <0.75>,
                                    'edge_shadow': <0.35>,
                                    'shadow': <0.35>
                                }>
                            }>,
                            <{
                                'type': <'noise'>,
                                'id': <'effect_man_glass_noise'>,
                                'params': <{
                                    'noise': <0.06>
                                }>
                            }>
                        ]>
                    },
                    'pipeline_man_windows': {
                        'name': <'MAN Glass Windows'>,
                        'effects': <[
                            <{
                                'type': <'dual_kawase_blur'>,
                                'id': <'effect_man_windows_blur'>,
                                'params': <{
                                    'unscaled_radius': <40>,
                                    'brightness': <0.9>
                                }>
                            }>,
                            <{
                                'type': <'luminosity'>,
                                'id': <'effect_man_windows_luminosity'>,
                                'params': <{
                                    'saturation_multiplicator': <1.3>
                                }>
                            }>
                        ]>
                    },'''
    text, n = re.subn(r"(\n                    'pipeline_default': \{)", man_pipelines + r"\1", text, count=1)
    assert n == 1, 'pipelines'
    x.write_text(text)


def build_tiling(stage, schemas, locale):
    """From the release build of 18.0: its JavaScript is the plain output of the TypeScript."""
    src = SRC / 'tilingshell-release'
    d = stage / 'man-tiling@man.invalid'
    shutil.copytree(src, d)
    for n in ('prefs.js', 'prefs.css', 'resources.gresource', 'schemas'):
        p = d / n
        shutil.rmtree(p) if p.is_dir() else p.unlink()
    shutil.copy(SRC / 'tilingshell/LICENSE', d / 'COPYING')
    rename_tree(d, RENAMES['tiling'])
    (d / 'components/windowManager/tilingShellWindowManager.js').rename(d / 'components/windowManager/manTilingWindowManager.js')
    add_prefs(d / 'extension.js', 'multitasking')
    metadata(d / 'metadata.json', 'man-tiling@man.invalid', 'MAN Window Tiling', "MAN's window tiling.", 'com.man.desktop.tiling', 'man-tiling')
    for mo in (d / 'locale').rglob('*.mo'):
        target = locale / mo.parent.parent.name / 'LC_MESSAGES/man-tiling.mo'
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.move(mo, target)
    shutil.rmtree(d / 'locale')
    # Its icons: same files, under MAN's resource path.
    work = Path(tempfile.mkdtemp())
    shutil.copytree(SRC / 'tilingshell/gresources', work / 'g')
    sub(work / 'g/resources.gresource.xml', '/org/gnome/Shell/Extensions/tilingshell', '/com/man/desktop/tiling')
    subprocess.run([os.environ.get('GLIB_COMPILE_RESOURCES', 'glib-compile-resources'), '--sourcedir', work / 'g', '--target', d / 'resources.gresource', work / 'g/resources.gresource.xml'], check=True,
                   env=dict(os.environ, PATH=str(HOST / 'usr/bin') + ':' + os.environ['PATH'], LD_LIBRARY_PATH=str(HOST / 'usr/lib/x86_64-linux-gnu')))
    x = schemas / 'com.man.desktop.tiling.gschema.xml'
    x.write_text(rename((src / 'schemas/org.gnome.shell.extensions.tilingshell.gschema.xml').read_text(), RENAMES['tiling']))


def add_notice(folder, key):
    name, url, rev, lic = UPSTREAM[key]
    (folder / 'NOTICE').write_text(f"This program is a modified version of {name} ({url}, {rev}), licensed under the {lic} (see COPYING).\nMAN changed its names, settings, menus and defaults and removed its preferences window (November 2026).\nThe changes are in src/man-desktop of MAN's repository; /usr/share/doc/man-desktop-shell/copyright has how to get the source.\n")


def check_no_names(root):
    """Nothing but license texts and leading copyright comments may name the projects."""
    bad = re.compile(r'dash.to.dock|dashtodock|blur.my.shell|tiling.?shell|aunetx|micxgx|domferr|ferrarodomenico|ko-fi|patreon', re.I)
    found = []
    for f in root.rglob('*'):
        if not f.is_file() or f.name in ('COPYING', 'NOTICE', 'copyright') or f.suffix not in TEXT | {'.desktop'}:
            continue
        s = f.read_text(encoding='utf-8', errors='replace')
        m = re.match(r'\s*(/\*.*?\*/\s*|(//[^\n]*\n\s*)+)', s, re.S)
        if m and re.search(r'copyright|license|gnu', m.group(0), re.I):
            s = s[len(m.group(0)):]
        for line in s.splitlines():
            if bad.search(line):
                found.append(f'{f.relative_to(root)}: {line.strip()[:110]}')
    return found


root = Path(tempfile.mkdtemp())
ext = root / 'usr/share/gnome-shell/extensions'
schemas = root / 'usr/share/glib-2.0/schemas'
locale = root / 'usr/share/locale'
schemas.mkdir(parents=True)
build_blur(ext, schemas)
build_tiling(ext, schemas, locale)
shutil.copytree(HERE / 'man-look', ext / 'man-look@man.invalid')
shutil.move(ext / 'man-look@man.invalid/com.man.desktop.copy-text.gschema.xml', schemas)
# Quick Look (Space in Files): its name and icon in the bar.
(root / 'usr/share/applications').mkdir(parents=True)
(root / 'usr/share/applications/org.gnome.NautilusPreviewer.desktop').write_text('[Desktop Entry]\nType=Application\nName=Quick Look\nExec=/usr/bin/sushi %f\nIcon=org.gnome.Papers\nNoDisplay=true\n')
shutil.copytree(HERE / 'man-dock', ext / 'man-dock@man.invalid')
# MAN Bar: one bar at the bottom (MAN button, apps, status pills), MAN's desktop
# since 1.8; the dock stays for the classic layout.
shutil.copytree(HERE / 'man-bar', ext / 'man-bar@man.invalid')
shutil.move(ext / 'man-bar@man.invalid/com.man.desktop.bar.gschema.xml', schemas)
# MAN Focus: Focus modes (Settings > Focus, Quick Settings > Focus).
shutil.copytree(HERE / 'man-focus', ext / 'man-focus@man.invalid')
shutil.move(ext / 'man-focus@man.invalid/com.man.focus.gschema.xml', schemas)
shutil.move(ext / 'man-dock@man.invalid/com.man.desktop.dock.gschema.xml', schemas)
# MAN Widgets: the sidebar; its widgets are drawn by the package man-widgets.
shutil.copytree(HERE / 'man-widgets', ext / 'man-widgets@man.invalid')
shutil.move(ext / 'man-widgets@man.invalid/com.man.desktop.widgets.gschema.xml', schemas)
# MAN Login: login and lock screens; the login screen reads the users' pictures
# from /var/lib/man-login, written by the helper through pkexec.
shutil.copytree(HERE / 'man-login', ext / 'man-login@man.invalid')
shutil.move(ext / 'man-login@man.invalid/com.man.desktop.login.gschema.xml', schemas)
# MAN Glass: the glass look, on by itself on fast computers (man-glass-check at
# start-up), Settings > Appearance > Glass Effects.
shutil.copytree(HERE / 'man-glass', ext / 'man-glass@man.invalid')
shutil.move(ext / 'man-glass@man.invalid/com.man.desktop.glass.gschema.xml', schemas)
for src, dest in [('man-glass-check', 'usr/libexec/man/man-glass-check'),
                  ('man-glass-check.service', 'usr/lib/systemd/system/man-glass-check.service')]:
    (root / dest).parent.mkdir(parents=True, exist_ok=True)
    shutil.move(ext / 'man-glass@man.invalid' / src, root / dest)
LOGIN = HERE / 'login-system'
for src, dest in [('man-login-background', 'usr/libexec/man/man-login-background'),
                  ('com.man.login-background.policy', 'usr/share/polkit-1/actions/com.man.login-background.policy'),
                  ('man-login.tmpfiles', 'usr/lib/tmpfiles.d/man-login.conf'),
                  ('96-man-login', 'usr/share/gdm/dconf/96-man-login')]:
    (root / dest).parent.mkdir(parents=True, exist_ok=True)
    shutil.copy(LOGIN / src, root / dest)
for key in UPSTREAM:
    add_notice(ext / f'man-{key}@man.invalid', key)
shutil.copy(HERE / '20_man-desktop-shell.gschema.override', schemas)
# MAN Cursors: MAN's own mouse pointers (drawn by man-cursors/make-cursors.py).
subprocess.run([sys.executable, str(HERE / 'man-cursors/make-cursors.py'), str(root / 'usr/share/icons/MAN-Cursors')], check=True)
problems = check_no_names(root)
if problems:
    print('\n'.join(problems[:60]))
    print(len(problems), 'traces left')
doc = root / 'usr/share/doc/man-desktop-shell'
doc.mkdir(parents=True)
text = "MAN's Blur and Window Tiling are modified versions of these GNU GPL programs;\nthe license texts are next to the programs (COPYING in each folder under\n/usr/share/gnome-shell/extensions). MAN changed names, settings and menus, removed their\npreference windows, and sets its own defaults. MAN Corporation provides the source on\nrequest for three years; the changes are in src/man-desktop of MAN's repository.\n\n"
text += ''.join(f'  {u[0]}: {u[1]}, {u[2]}, {u[3]}\n' for u in UPSTREAM.values())
(doc / 'copyright').write_text(text)
(root / 'DEBIAN').mkdir()
(root / 'DEBIAN/control').write_text(f'''Package: man-desktop-shell
Version: {VERSION}
Architecture: all
Maintainer: MAN Developers <dev@man.local>
Section: gnome
Priority: optional
Depends: gnome-shell (>= 51~), gnome-shell (<< 52~)
Description: MAN's bar, dock, glass look, mouse pointers, blur effects, window tiling, login screen and dialog look
 Parts of MAN's desktop. They are set up in Settings.
''')
(root / 'DEBIAN/postinst').write_text('''#!/bin/sh
set -e
if [ "$1" = configure ]; then
    glib-compile-schemas /usr/share/glib-2.0/schemas
    systemd-tmpfiles --create /usr/lib/tmpfiles.d/man-login.conf || true
    # Glass Effects: decide for this computer now, and at every start.
    systemctl enable man-glass-check.service >/dev/null 2>&1 || true
    /usr/libexec/man/man-glass-check || true
    # Flatpak apps read the MAN look (~/.config/gtk-4.0/gtk.css) like the other apps.
    if command -v flatpak >/dev/null 2>&1; then flatpak override --system --filesystem=xdg-config/gtk-4.0:ro --filesystem=xdg-config/gtk-3.0:ro >/dev/null 2>&1 || true; fi
    # The login screen's own settings (MAN Login on).
    if [ -x /usr/share/gdm/generate-config ]; then
        /usr/share/gdm/generate-config || true
    fi
fi
''')
(root / 'DEBIAN/postinst').chmod(0o755)
for dirpath, dirs, files in os.walk(root):
    os.chmod(dirpath, 0o755)
    for f in files:
        p = Path(dirpath) / f
        if p.name not in ('postinst', 'man-login-background', 'man-glass-check'):
            p.chmod(0o644)
        else:
            p.chmod(0o755)
OUT.parent.mkdir(parents=True, exist_ok=True)
subprocess.run(['dpkg-deb', '--root-owner-group', '-Zxz', '-b', root, OUT], check=True, stdout=subprocess.DEVNULL)
print('built', OUT, sum(1 for _ in root.rglob('*') if _.is_file()), 'files')
sys.exit(1 if problems else 0)
