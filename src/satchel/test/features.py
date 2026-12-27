#!/usr/bin/env python3
"""Sound, camera, the MAN Bar, shortcuts, events, opening files and actions: from inside the sandbox."""
import json, os, pathlib, shutil, socket, subprocess, sys, tempfile, time
ROOT = pathlib.Path(__file__).resolve().parent.parent; bad = 0
def check(name, ok, more=''):
    global bad; bad += not ok; print(('ok    ' if ok else 'FAIL  ') + name, '' if ok else more, flush=True)
W = pathlib.Path(tempfile.mkdtemp(prefix='satchel-')); home = W / 'home'; home.mkdir(); (W / 'rt').mkdir(mode=0o700); b = W / 'bin'; b.mkdir()
shutil.copy2(ROOT / 'target/debug/satchel-run', b); shutil.copy2(ROOT / 'target/gtk/debug/satchel-camera', b)
def script(n, t): (b / n).write_text(t); (b / n).chmod(0o755)
script('satchel-ask', f'#!/bin/sh\necho "$@" >> {W}/asked\nprintf allow\n')
script('pw-cat', f'#!/bin/sh\necho "$@" >> {W}/pw\ncase "$1" in --playback) cat > {W}/heard;; *) while :; do printf "\\001\\002"; done;; esac\n')
script('gsettings', f'''#!/bin/sh
case "$1 $3" in "get active") cat {W}/focus 2>/dev/null || echo "''";; "get color-scheme") echo "'prefer-dark'";; "get accent-color") echo "'teal'";; "get toolkit-accessibility") echo false;;
"monitor ") [ "$2" = com.man.focus ] && {{ while [ ! -e {W}/focus ]; do sleep .1; done; echo "active: 'work'"; }}; sleep 30;; esac
''')
env = {'HOME': str(home), 'PATH': f'{b}:' + os.environ['PATH'], 'XDG_RUNTIME_DIR': str(W / 'rt'), 'LANG': 'C.UTF-8', 'SATCHEL_CAMERA_SOURCE': 'videotestsrc num-buffers=30 pattern=red'}
app = W / 'app'; arch = os.uname().machine; (app / f'bin/{arch}').mkdir(parents=True); (app / 'resources').mkdir()
(app / 'satchel.toml').write_text('id="com.example.all"\nname="All"\nversion="1"\ndeveloper="x"\n' + ''.join(f'[permissions.{p}]\nreason="r"\n' for p in ('microphone', 'camera', 'shortcuts')) + '[[shortcuts]]\nid="go"\nname="Go"\nkeys="<Super><Shift>g"\n[[actions]]\nid="new"\nname="New"\n')
(app / f'bin/{arch}/app').write_text('''#!/usr/bin/python3
import socket, json, os, array, sys
def conn(): s = socket.socket(socket.AF_UNIX); s.connect(os.environ['SATCHEL_SOCKET']); return s
s = conn()
def call(**k):
    s.sendall(json.dumps(k).encode() + b'\\n'); m, anc, *_ = s.recvmsg(65536, 100); return json.loads(m).get('ok', json.loads(m)), ([array.array('i', d)[0] for _, _, d in anc] or [None])[0]
def say(k, v): print(json.dumps([k, v]), flush=True)
e = conn(); e.sendall(b'{"call":"events"}\\n'); e = e.makefile()
say('first', json.loads(e.readline())); n, f = call(call='next_file'); say('file', [n, os.read(f, 99).decode()])
say('look', call(call='look')[0]); say('focus', call(call='focus')[0])
r, f = call(call='play', rate=48000, channels=1); os.write(f, b'sound!'); os.close(f)
r, f = call(call='record', rate=16000, channels=1); say('mic', os.read(f, 4).hex()); os.close(f)
r, f = call(call='camera', width=64, height=48); p = b''
while len(p) < 64 * 48 * 3: p += os.read(f, 65536)
say('camera', [p[0] > 200, p[1] < 60, p[2] < 60]); os.close(f)
say('odd size', call(call='camera', width=63, height=48)[0]); say('bad pill', call(call='bar', color='red; x: y')[0])
say('bar', call(call='bar', text='1:23', color='#26ea75', progress=7)[0]); say('keys', call(call='shortcuts')[0])
say('css', open('/home/app/.config/gtk-4.0/gtk.css').read())
say('hidden', [os.path.exists('/run/user/app/bus'), sorted(os.listdir('/run/satchel'))])
print('READY', flush=True)
for l in e: say('event', json.loads(l))
''')
(app / f'bin/{arch}/app').chmod(0o755); (W / 'note.txt').write_text('the note'); (W / 'two.txt').write_text('2'); (home / '.config/gtk-4.0').mkdir(parents=True); (home / '.config/gtk-4.0/gtk.css').write_text('/* glass */')
p = None
try:
    p = subprocess.Popen([b / 'satchel-run', '--dev', app, '--action', 'new', W / 'note.txt'], env=env, stdout=subprocess.PIPE, text=True); got = {}
    for l in p.stdout:
        if l == 'READY\n': break
        k, v = json.loads(l); got[k] = v
    check('opened with an action and a file', got.get('first') == {'event': 'opened', 'action': 'new', 'files': 1} and got['file'] == ['note.txt', 'the note'], got)
    check('look and Focus', got['look'] == {'dark': True, 'accent': 'teal', 'font': ''} and got['focus'] is False, got)
    time.sleep(.3); check('sound reaches the speakers', (W / 'heard').read_bytes() == b'sound!'); check('microphone', got['mic'] == '01020102', got); check('camera', got['camera'] == [True] * 3, got)
    check('wrong wishes are refused with a fix', 'fix' in got['odd size'] and 'fix' in got['bad pill'], got)
    d = next((W / 'rt/satchel-live').iterdir()); s = json.loads((d / 'state.json').read_text()); print(s)
    check('pill and shortcut reach the desktop', s['pill'] == {'text': '1:23', 'icon': '', 'color': '#26ea75', 'progress': 1.0} and s['shortcuts'][0]['keys'] == '<Super><Shift>g', s)
    check('asked for each', [l.split()[1] for l in (W / 'asked').read_text().splitlines()] == ['microphone', 'camera', 'shortcuts'])
    check("MAN's glass reaches the app", got['css'] == '/* glass */'); check('the desktop side is hidden from the app', got['hidden'] == [False, ['api', 'net']], got)
    def tell(v): c = socket.socket(socket.AF_UNIX); c.connect(str(d / 'control')); c.sendall(json.dumps(v).encode() + b'\n'); c.close()
    nxt = lambda: json.loads(p.stdout.readline())[1]
    tell({'event': 'bar'}); check('click on the pill', nxt() == {'event': 'bar'}); tell({'event': 'shortcut-taken', 'id': 'go'}); check('keys already in use', nxt() == {'event': 'shortcut-taken', 'id': 'go'}); tell({'event': 'shortcut', 'id': 'go'}); check('shortcut pressed', nxt() == {'event': 'shortcut', 'id': 'go'})
    (W / 'focus').write_text("'work'"); check('Focus turned on', nxt() == {'event': 'focus', 'on': True})
    tell({'event': 'open', 'opening': {'action': None, 'files': [str(W / 'two.txt')]}}); check('opened again: the open app hears it', nxt() == {'event': 'opened', 'action': None, 'files': 1})
    kids = subprocess.run(['pgrep', '-f', 'satchel-camera|pw-cat'], capture_output=True, text=True).stdout
    subprocess.run(['pkill', '-P', str(p.pid), 'bwrap']); p.wait(10); check('all is gone afterwards', not list((W / 'rt/satchel-live').iterdir()) and not list((W / 'rt/satchel').iterdir()))
finally:
    if p and p.poll() is None: p.kill()
    shutil.rmtree(W, ignore_errors=True)
print('FAILED' if bad else 'all good', bad or ''); sys.exit(bool(bad))
