#!/usr/bin/env python3
"""A developer makes an app with the satchel command; a user drops it in and out of the Satchels folder."""
import os
os.environ |= {"LANG": "C.UTF-8", "LC_ALL": "", "LANGUAGE": ""}  # the messages are read in English
import json, os, pathlib, re, shutil, subprocess, sys, tempfile, time
ROOT = pathlib.Path(__file__).resolve().parent.parent; SDK = pathlib.Path.home() / 'Documents/satchel-sdk'
bad = 0
def check(name, ok, more=''):
    global bad; bad += not ok; print(('ok    ' if ok else 'FAIL  ') + name, '' if ok else more, flush=True)
W = pathlib.Path(tempfile.mkdtemp(prefix='satchel-')); home = W / 'home'; home.mkdir(); (W / 'rt').mkdir(mode=0o700); b = W / 'bin'; b.mkdir()
shutil.copy2(ROOT / 'target/debug/satchel-run', b); shutil.copy2(SDK / 'target/debug/satchel', b)
(b / 'satchel-ask').write_text(f'#!/bin/sh\necho "$@" >> {W}/asked\nprintf allow\n'); (b / 'gdbus').write_text(f'#!/bin/sh\necho "$@" >> {W}/notes\n')
(b / 'gio').write_text(f'#!/bin/sh\necho "$@" >> {W}/gio\n')
for f in b.iterdir(): f.chmod(0o755)
real = os.environ['HOME']
env = {'HOME': str(home), 'PATH': f'{b}:' + os.environ['PATH'], 'XDG_RUNTIME_DIR': str(W / 'rt'), 'USER': 'dev', 'LANG': 'C.UTF-8', 'CARGO_HOME': os.environ.get('CARGO_HOME', real + '/.cargo'), 'RUSTUP_HOME': os.environ.get('RUSTUP_HOME', real + '/.rustup'), 'SATCHEL_SDK': str(SDK)}
def run(*a, cwd=W, **e): return subprocess.run(list(map(str, a)), env=env | e, cwd=cwd, capture_output=True, text=True, timeout=100, stdin=subprocess.DEVNULL)
def wait(f, t=8):
    end = time.time() + t
    while time.time() < end:
        if f(): return True
        time.sleep(.05)
    return False
watcher = None
try:
    r = run('satchel', 'new', 'Tea Time', '--plain'); P = W / 'Tea Time'; check('satchel new', r.returncode == 0, r)
    r = run('satchel', 'run', cwd=P); check('satchel run, in the sandbox', 'Hello from Tea Time!' in r.stdout and '/home/app' in r.stdout, r)
    main = P / 'src/main.rs'; good = main.read_text()
    main.write_text('fn main() {\n    let n = 1;\n    n = 2;\n    println!("{n}");\n}\n'); r = run('satchel', 'check', cwd=P); print(r.stderr)
    check('an error says where, what and how', r.returncode == 1 and 'src/main.rs, line 3' in r.stderr and 'let mut' in r.stderr and 'How to fix it' in r.stderr, r)
    r = run('satchel', 'check', '--json', cwd=P); f = [json.loads(l)['finding'] for l in r.stdout.splitlines() if 'finding' in l]; c = next((x['change'] for x in f if x['change']), None)
    if c: t = main.read_bytes(); main.write_bytes(t[:c['start']] + c['text'].encode() + t[c['end']:])
    r = run('satchel', 'check', cwd=P); check('the offered change fixes it', bool(c) and r.returncode == 0, (f, r))
    toml = (P / 'satchel.toml').read_text(); (P / 'satchel.toml').write_text(toml.replace('version', 'versoin')); r = run('satchel', 'check', cwd=P); check('a mistake in satchel.toml names its line', 'line 4' in r.stderr, r); (P / 'satchel.toml').write_text(toml)
    main.write_text(good); r = run('satchel', 'build', cwd=P); satch = P / 'build/Tea Time.satch'; check('satchel build', satch.exists(), r); r = run('satchel', 'check', satch); print(r.stdout); check('satchel check FILE', 'Tea Time 1.0 (com.dev.teatime)' in r.stdout, r)

    watcher = subprocess.Popen([b / 'satchel-run', '--watch'], env=env, stdout=subprocess.DEVNULL); S = home / 'Satchels'; check('the folder is made', wait(S.is_dir)); time.sleep(.3)
    L = home / '.local/share/applications/satchel-com.dev.teatime.desktop'; apps = home / '.local/share/satchel/apps'
    t = time.time(); shutil.copy(satch, S); check('dropped in: appears in the launcher', wait(L.exists)); print(f'      after {time.time() - t:.2f} s'); print(L.read_text())
    check('Files shows its icon', wait(lambda: (W / 'gio').exists() and 'Tea Time.satch metadata::custom-icon file:///' in (W / 'gio').read_text()))
    r = run('satchel-run', 'com.dev.teatime'); check('opens; asked once who made it', 'Hello from Tea Time!' in r.stdout and (W / 'asked').read_text().startswith('first '), r)
    run('satchel-run', 'com.dev.teatime'); check('not asked a second time', len((W / 'asked').read_text().splitlines()) == 1)
    v = subprocess.run(['desktop-file-validate', L], capture_output=True, text=True) if shutil.which('desktop-file-validate') else None; check('launcher entry is valid', not v or v.returncode == 0, v)

    (P / 'satchel.toml').write_text(toml.replace('"1.0"', '"1.1"')); r = run('satchel', 'install', cwd=P)
    check('satchel install updates it', wait(lambda: '"1.1"' in run('satchel-run', '--list').stdout), r); check('the old one is cleaned up', wait(lambda: len([d for d in apps.iterdir() if d.is_dir()]) == 1))
    good_bytes = satch.read_bytes(); f = S / 'Tea Time.satch'
    with open(f, 'wb') as o:
        o.write(good_bytes[:len(good_bytes) // 2]); o.flush(); time.sleep(1); check('while copying, the installed app stays', L.exists()); o.write(good_bytes[len(good_bytes) // 2:])
    time.sleep(1); check('after copying, still there', L.exists())
    (W / 'other').mkdir(); r = run('satchel', 'build', cwd=P, XDG_CONFIG_HOME=str(W / 'other')); shutil.copy(satch, f)
    check('another developer cannot replace it', wait(lambda: 'different developer' in (W / 'notes').read_text()) and '"1.1"' in run('satchel-run', '--list').stdout, (W / 'notes').read_text())
    (S / 'bad.satch').write_text('nonsense'); check('a broken file is explained', wait(lambda: 'bad.satch could not be added' in (W / 'notes').read_text()))
    f.unlink(); check('taken out: gone from the launcher', wait(lambda: not L.exists()) and not [d for d in apps.iterdir() if d.is_dir()]); check('its data is kept', (home / '.local/share/satchel/data/com.dev.teatime').is_dir())
    (apps / 'com.dev.later.json').write_text('{"from": "a newer MAN"}'); (apps / 'com.dev.later@0011').mkdir(); (apps / 'com.dev.none@0011').mkdir(); run('satchel-run', '--sync')
    check('what a newer MAN noted stays, the rest is cleaned up', (apps / 'com.dev.later@0011').is_dir() and not (apps / 'com.dev.none@0011').exists())
    r = run('satchel-run', '--forget', 'com.dev.teatime'); check('and can be deleted', r.returncode == 0 and not (home / '.local/share/satchel/data/com.dev.teatime').exists(), r)
    # From the Satchel Store: it was looked at there and the user pressed Get, so nothing is asked.
    before = (W / 'asked').read_text(); away = W / 'away'; away.mkdir(); v1 = away / 'one.satch'; v1.write_bytes(good_bytes)
    r = run('satchel-run', '--store', v1); check('the store adds an app', r.returncode == 0 and wait(L.exists) and (S / 'Tea Time.satch').is_file(), r)
    r = run('satchel-run', 'com.dev.teatime'); check('it opens and nothing was asked', 'Hello from Tea Time!' in r.stdout and (W / 'asked').read_text() == before, r)
    v2 = away / 'two.satch'; (P / 'satchel.toml').write_text(toml.replace('"1.0"', '"1.2"')); run('satchel', 'build', cwd=P); shutil.copy(satch, v2)
    r = run('satchel-run', '--store', v2); check('the store updates it', r.returncode == 0 and '"1.2"' in run('satchel-run', '--list').stdout and len(list(S.glob('Tea*.satch'))) == 1, r)
    run('satchel', 'build', cwd=P, XDG_CONFIG_HOME=str(W / 'other')); shutil.copy(satch, away / 'three.satch'); kept = (S / 'Tea Time.satch').read_bytes()
    r = run('satchel-run', '--store', away / 'three.satch'); check('not from another developer', r.returncode != 0 and (S / 'Tea Time.satch').read_bytes() == kept, r)
    t = bytearray(v2.read_bytes()); t[-20] ^= 1; (away / 'four.satch').write_bytes(t)
    r = run('satchel-run', '--store', away / 'four.satch'); check('a changed file is refused', r.returncode != 0 and (S / 'Tea Time.satch').read_bytes() == kept, r)
    # Removing asks first: the command before, the folder after (Files does not ask).
    T = home / '.local/share/Trash'; (T / 'files').mkdir(parents=True); (T / 'info').mkdir()
    def trash(p, n):  # what Files does
        (T / f'info/{n}.trashinfo').write_text(f'[Trash Info]\nPath={str(p).replace(" ", "%20")}\nDeletionDate=2026-12-28T20:00:0{n[-1]}\n'); p.rename(T / 'files' / n)
    def say(a): (b / 'satchel-ask').write_text(f'#!/bin/sh\necho "$@" >> {W}/asked\nprintf {a}\n')
    app = S / 'Tea Time.satch'; asked = lambda: (W / 'asked').read_text().splitlines()[-1]
    say('deny'); told = (W / 'notes').read_text().count('was removed'); trash(app, 'a.satch.1'); check('thrown away in Files: asked, and put back', wait(lambda: app.is_file() and L.exists()) and asked().startswith('removed ') and not list((T / 'info').iterdir()) and (W / 'notes').read_text().count('was removed') == told, asked())
    r = run('satchel-run', '--remove', 'com.dev.teatime'); wait(lambda: asked().startswith('remove ')); time.sleep(.5); check('--remove asks; no: it stays', app.is_file() and asked().startswith('remove '), (r, asked()))
    say('allow'); n = len((W / 'asked').read_text().splitlines()); trash(app, 'b.satch.2'); check('yes: it is gone', wait(lambda: len((W / 'asked').read_text().splitlines()) == n + 1) and not app.exists() and wait(lambda: not L.exists()))
    (T / 'files/b.satch.2').rename(app); (T / 'info/b.satch.2.trashinfo').unlink(); check('taken back by hand: it is there again', wait(L.exists))
    (b / 'gio').write_text(f'#!/bin/sh\n[ "$1" = trash ] && mv "$3" {T}/files/c.satch.3 && printf "[Trash Info]\\nPath=%s\\nDeletionDate=2026-12-28T20:00:03\\n" "$(echo "$3" | sed "s/ /%20/g")" > {T}/info/c.satch.3.trashinfo\nexit 0\n')
    r = run('satchel-run', '--remove', 'com.dev.teatime', '--yes'); time.sleep(1.2); check('the store asked already: not asked again', r.returncode == 0 and not app.exists() and not L.exists() and len((W / 'asked').read_text().splitlines()) == n + 1, (r, asked()))
finally:
    if watcher: watcher.terminate(); watcher.wait()
    shutil.rmtree(W, ignore_errors=True)
print('FAILED' if bad else 'all good', bad or ''); sys.exit(bool(bad))
