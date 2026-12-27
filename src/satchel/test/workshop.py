#!/usr/bin/env python3
"""The permission `developer`: a tool like Atelier gets one folder, and what it builds runs in a sandbox of its own."""
import os
os.environ |= {"LANG": "C.UTF-8", "LC_ALL": "", "LANGUAGE": ""}  # the messages are read in English
import json, os, pathlib, shutil, subprocess, sys, tempfile, time
ROOT = pathlib.Path(__file__).resolve().parent.parent; SDK = ROOT.parents[2] / 'satchel-sdk/target/debug/satchel'; bad = 0
def check(name, ok, more=''):
    global bad; bad += not ok; print(('ok    ' if ok else 'FAIL  ') + name, '' if ok else more, flush=True)
W = pathlib.Path(tempfile.mkdtemp(prefix='satchel-')); home = W / 'home'; (W / 'rt').mkdir(mode=0o700); b = W / 'bin'; b.mkdir(); arch = os.uname().machine
work = home / 'Atelier'; (home / 'Satchels').mkdir(parents=True); (home / 'secret.txt').write_text('SECRET')
shutil.copy2(ROOT / 'target/debug/satchel-run', b)
def script(p, t): p.parent.mkdir(parents=True, exist_ok=True); p.write_text(t); p.chmod(0o755)
script(b / 'satchel-ask', f'#!/bin/sh\necho "$@" >> {W}/asked\nprintf "$(cat {W}/answer)"\n'); (W / 'answer').write_text('allow')
script(b / 'notify-send', '#!/bin/sh\n'); script(b / 'gdbus', f'#!/bin/sh\necho "$@" >> {W}/shown\n'); script(b / 'gio', '#!/bin/sh\n')
script(b / 'gsettings', '#!/bin/sh\n[ "$1" = monitor ] && sleep 30; echo false\n')
key = W / 'own.key'; key.write_bytes(b'k' * 32)
der = bytes.fromhex('302e020100300506032b657004220420') + b'k' * 32
pub = subprocess.run(['openssl', 'pkey', '-inform', 'DER', '-pubout', '-outform', 'DER'], input=der, capture_output=True).stdout[-32:].hex()
env = {'HOME': str(home), 'PATH': f'{b}:' + os.environ['PATH'], 'XDG_RUNTIME_DIR': str(W / 'rt'), 'LANG': 'C.UTF-8', 'SATCHEL_TEST_OWN_KEY': pub}
def pack(name, id, code, more='', own=True, version='1'):
    """a finished .satch, made by the SDK's own code from a program that is a script"""
    d = W / f'p-{name}'; shutil.rmtree(d, ignore_errors=True); (d / 'src').mkdir(parents=True)
    (d / 'satchel.toml').write_text(f'id="{id}"\nname="{name}"\nversion="{version}"\ndeveloper="x"\n{more}')
    script(d / 'fake/cargo', f'''#!/bin/sh
printf '%s\\n' '{{"reason":"compiler-artifact","target":{{"name":"a"}},"executable":"{d}/prog"}}'
'''); script(d / 'prog', code)
    e = {**env, 'PATH': f'{d}/fake:' + env['PATH'], 'SATCHEL_KEY': str(key if own else W / 'other.key')}
    if not own: e.pop('SATCHEL_TEST_OWN_KEY')
    r = subprocess.run([SDK, 'build'], cwd=d, env=e, capture_output=True, text=True); return d / f'build/{name}.satch', r
CALL = '''#!/usr/bin/python3
import socket, json, os, array, sys, time
def call(**k):
    s = socket.socket(socket.AF_UNIX); s.connect(os.environ['SATCHEL_SOCKET']); s.sendall(json.dumps(k).encode() + b'\\n'); m, anc, *_ = s.recvmsg(65536, 100)
    f = ([array.array('i', d)[0] for _, _, d in anc] or [None])[0]; return json.loads(m), f and socket.socket(fileno=f)
def say(k, v): print(json.dumps([k, v]), flush=True)
'''
DEV = '[permissions.developer]\nreason="To make apps"\n'
try:
    tool = CALL + r'''
H = '/home/app/Atelier'
def ls(p):
    try: return sorted(os.listdir(p))
    except OSError as e: return str(e)
say('sees', [ls(H), ls('/home/man'), os.path.exists(os.environ['HOME'] + '/secret.txt'), ls('/home')])
def project(name, code, id='com.example.made'):
    d = f'{H}/{name}/target/satchel/app'; os.makedirs(f'{d}/bin/' + os.uname().machine); os.makedirs(f'{d}/resources')
    open(f'{d}/satchel.toml', 'w').write(f'id="{id}"\nname="Made"\nversion="1"\ndeveloper="x"\n'); p = f'{d}/bin/{os.uname().machine}/app'; open(p, 'w').write(code); os.chmod(p, 0o755); return d
project('good', "#!/bin/sh\necho hello from inside; echo oops >&2; ls /home/app; ls -d /home/app/Atelier; exit 3\n")
a, s = call(call='develop_run', project='good'); out = b''
while True:
    d = s.recv(4096)
    if not d: break
    out += d
say('run', out.decode())
project('long', "#!/bin/sh\necho up; sleep 777\n"); a, s = call(call='develop_run', project='long'); s.recv(99); say('up', 1); sys.stdin.readline(); s.close(); say('closed', 1)
secret = sys.stdin.readline().strip()
d = project('link', '#!/bin/sh\n'); os.symlink(secret, d + '/resources/x'); say('link', call(call='develop_run', project='link')[0])
os.makedirs(H + '/dir/target/satchel'); os.symlink(os.path.dirname(secret), H + '/dir/target/satchel/app'); say('folder link', call(call='develop_run', project='dir')[0])
for n, p in (('above', '../..'), ('absolute', '/etc'), ('empty', '')): say(n, call(call='develop_run', project=p)[0])
say('install outside', call(call='develop_install', file='../secret.txt')[0]); os.symlink(secret, H + '/s.satch'); say('install link', call(call='develop_install', file='s.satch')[0])
project('own', '#!/bin/sh\necho RAN\n', 'com.mancorporation.fake'); a, s = call(call='develop_run', project='own'); out = b''
while True:
    d = s.recv(4096)
    if not d: break
    out += d
say('own id', out.decode())
say('add', call(call='develop_install', file='Other.satch')[0]); say('reveal', call(call='develop_reveal', file='good')[0])
say('plugins', call(call='develop_plugins')[0]); a, s = call(call='develop_plugin', id='com.example.plug'); s.sendall(b'word\n'); say('plugin', s.recv(99).decode()); s.close()
say('not a plugin', call(call='develop_plugin', id='com.mancorporation.tool')[0])
say('end', 1)
'''
    f, r = pack('Tool', 'com.mancorporation.tool', tool, DEV); check('MAN Corporation signs its own', f.exists(), r.stderr)
    f2, r = pack('Fake', 'com.mancorporation.fake', '#!/bin/sh\n', own=False); check('nobody else gets its name', not f2.exists() and 'belong to MAN' in r.stderr, r.stderr)
    f2, r = pack('Fake', 'com.example.fake', '#!/bin/sh\n', DEV, own=False); check('nor the permission', not f2.exists() and "own tools" in r.stderr, r.stderr)
    e2 = {k: v for k, v in env.items() if k != 'SATCHEL_TEST_OWN_KEY'}
    r = subprocess.run([b / 'satchel-run', '--add', f], env=e2, capture_output=True, text=True); check('a file with another signature is refused when added', r.returncode != 0 and not list((home / 'Satchels').iterdir()), r)
    plug, r = pack('Plug', 'com.example.plug', '#!/bin/sh\nread l; echo "got $l"\n', 'plugin="atelier"\n'); shutil.copy(f, home / 'Satchels'); shutil.copy(plug, home / 'Satchels')
    r = subprocess.run([b / 'satchel-run', '--sync'], env=env, capture_output=True, text=True); check('both are added', 'Tool is ready' in r.stdout and 'Plug is ready' in r.stdout, r)
    subprocess.run([b / 'satchel-run', '--set', 'com.example.plug', 'internet', 'deny'], env=env); st = home / '.local/share/satchel/state/com.example.plug.json'; j = json.loads(st.read_text()); j['opened'] = True; st.write_text(json.dumps(j))
    (W / 'answer').write_text('deny'); r = subprocess.run([b / 'satchel-run', 'com.mancorporation.tool'], env=env, capture_output=True, text=True); check('No: it does not start', r.returncode == 0 and r.stdout == '' and not work.exists(), r)
    (W / 'answer').write_text('allow'); work.mkdir(); shutil.copy(pack('Other', 'com.example.other', '#!/bin/sh\n')[0], work)
    p = subprocess.Popen([b / 'satchel-run', 'com.mancorporation.tool'], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); got = {}
    for l in p.stdout:
        k, v = json.loads(l); got[k] = v
        if k == 'up':
            check('the app runs beside the tool', subprocess.run(['pgrep', '-f', 'sleep 777'], capture_output=True).returncode == 0); p.stdin.write('\n'); p.stdin.flush()
        if k == 'closed':
            time.sleep(.5); check('closing the stream closes the app', subprocess.run(['pgrep', '-f', 'sleep 777'], capture_output=True).returncode != 0); p.stdin.write(f'{home}/secret.txt\n'); p.stdin.flush()
        if k == 'end': break
    p.wait(10); asked = (W / 'asked').read_text().splitlines()
    check('asked again after No, never about who made it', [a.split()[0:2] for a in asked[:2]] == [['permission', 'developer']] * 2, asked)
    check('it sees the folder Atelier and nothing else', got['sees'] == [['Other.satch'], got['sees'][1], False, ['app']] and 'No such file' in got['sees'][1], got['sees'])
    check('the made app runs, in a sandbox without the folder', 'hello from inside' in got['run'] and 'oops' in got['run'] and '\0end 3\n' in got['run'] and "cannot access '/home/app/Atelier'" in got['run'], got['run'])
    for n in ('link', 'folder link', 'above', 'absolute', 'empty', 'install outside', 'install link', 'not a plugin'): check(f'refused: {n}', 'error' in got[n], got[n])
    check("a made app cannot use MAN Corporation's name", 'RAN' not in got['own id'] and '\0end 1' in got['own id'], got['own id'])
    check('adding asks the user', got['add'] == {'ok': None} and any(a.startswith('add ') for a in asked) and (home / 'Satchels/Other.satch').exists(), [got['add'], asked])
    check('shown in Files', got['reveal'] == {'ok': None} and f'file://{work}/good' in (W / 'shown').read_text(), [got['reveal'], (W / 'shown').read_text() if (W / 'shown').exists() else None])
    check('plugins', got['plugins'] == {'ok': [['com.example.plug', 'Plug']]} and got['plugin'] == 'got word\n', got)
    check('no copies are left', not list((home / '.local/share/satchel/data/.workshop').iterdir()))
finally:
    subprocess.run(['pkill', '-f', 'sleep 777']); shutil.rmtree(W, ignore_errors=True)
print('FAILED' if bad else 'all good', bad or ''); sys.exit(bool(bad))
