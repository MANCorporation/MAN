#!/usr/bin/env python3
"""Runs a hostile app in the real sandbox, then the questions, the internet and the folder."""
import json, os, pathlib, shutil, socket, subprocess, sys, tempfile, threading, time
HERE = pathlib.Path(__file__).resolve().parent; ROOT = HERE.parent
RUN = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / 'target/debug/satchel-run')
bad = 0
def check(name, ok, more=''):
    global bad; bad += not ok; print(('ok    ' if ok else 'FAIL  ') + name, '' if ok else more, flush=True)
W = pathlib.Path(tempfile.mkdtemp(prefix='satchel-')); home = W / 'home'; home.mkdir(); rt = W / 'rt'; rt.mkdir(mode=0o700); b = W / 'bin'; b.mkdir()
shutil.copy2(RUN, b / 'satchel-run'); RUN = b / 'satchel-run'
# Stands in for MAN's question window: answers what the test says and writes down what was asked.
(b / 'satchel-ask').write_text(f'#!/bin/sh\necho "$@" >> {W}/asked\ncat {W}/answer 2>/dev/null || exit 1\n'); (b / 'satchel-ask').chmod(0o755)
env = {'HOME': str(home), 'PATH': os.environ['PATH'], 'XDG_RUNTIME_DIR': str(rt), 'SATCHEL_TEST_ENV': 'x', 'LANG': 'C.UTF-8'}
def asked(): return (W / 'asked').read_text().splitlines() if (W / 'asked').exists() else []
def answer(t): (W / 'answer').write_text(t) if t is not None else (W / 'answer').unlink(missing_ok=True)
def run(*a, **k): return subprocess.run([RUN, *map(str, a)], env=env, capture_output=True, text=True, timeout=60, stdin=subprocess.DEVNULL, **k)
server = socket.create_server(('127.0.0.1', 0)); port = server.getsockname()[1]
victim = subprocess.Popen(['sleep', '100'])
arch = os.uname().machine
def app(name, perms='', body=None):
    d = W / name; (d / f'bin/{arch}').mkdir(parents=True); (d / 'resources').mkdir()
    (d / 'satchel.toml').write_text(f'id = "com.example.{name}"\nname = "{name.title()}"\nversion = "1.0"\ndeveloper = "Example"\n{perms}')
    p = d / f'bin/{arch}/app'
    if body: p.write_text(body); p.chmod(0o755)
    return d, p
try:
    d, p = app('probe'); src = (HERE / 'probe/probe.c').read_text()
    for k, v in {'HOME': home, 'UID': os.getuid(), 'VICTIM': victim.pid, 'PORT': port}.items(): src = src.replace(f'@{k}@', str(v))
    (W / 'p.c').write_text(src); subprocess.run(['gcc', '-w', '-o', p, W / 'p.c'], check=True)
    r = run('--dev', d); lines = [l for l in r.stdout.splitlines() if ': ' in l]
    print(r.stdout, r.stderr)
    check('hostile app: nothing open', len(lines) >= 30 and not any('OPEN' in l or 'BROKEN' in l for l in lines))
    check('exit code comes through', r.returncode == 7, r.returncode)
    check('its data is kept outside', (home / '.local/share/satchel/data/com.example.probe.dev/note').exists())
    check('nothing left in the runtime folder', not list((rt / 'satchel').iterdir()))

    curl = '#!/bin/sh\ncurl -s -m 20 -o /dev/null -w "%{http_code}\\n" -L https://example.com\ncurl -s -m 20 -o /dev/null -w "%{http_code}\\n" http://example.com\ncurl -s -m 5 -w "%{http_code}\\n" -o /dev/null http://127.0.0.1:' + str(port) + ' --noproxy ""\ncurl -s -m 5 -w "%{http_code}\\n" -o /dev/null http://192.168.50.59/\n'
    d, _ = app('noweb', body=curl); r = run('--dev', d)
    check('internet not listed: refused, says how to fix it', '200' not in r.stdout and 'permissions.internet' in r.stderr and not asked(), r)
    d, _ = app('web', '[permissions.internet]\nreason = "To test"\n', curl)
    answer('deny'); r = run('--dev', d); check("Don't Allow", '200' not in r.stdout and len(asked()) == 1, (r, asked()))
    r = run('--dev', d); check('not asked again', '200' not in r.stdout and len(asked()) == 1)
    run('--set', 'com.example.web.dev', 'internet', 'ask'); answer('allow'); r = run('--dev', d)
    check('Allow: pages load, home network stays closed', r.stdout.split() == ['200', '200', '502', '502'], r)
    check('asked once, with the reason', asked()[1:] == ['permission internet To test'], asked())
    d, _ = app('onehost', '[permissions.internet]\nreason = "x"\nhosts = ["example.org"]\n', curl); r = run('--dev', d); check('only the listed addresses', '200' not in r.stdout and 'hosts' in r.stderr, r)

    api = '''#!/usr/bin/python3
import socket, json, os, array
s = socket.socket(socket.AF_UNIX); s.connect(os.environ['SATCHEL_SOCKET'])
def call(**k):
    s.sendall(json.dumps(k).encode() + b'\\n'); m, anc, *_ = s.recvmsg(65536, 100); return json.loads(m), [array.array('i', d)[0] for _, _, d in anc]
print(json.dumps(call(call='status', what='internet')[0])); r, f = call(call='open_file', types=['txt']); print(json.dumps(r), os.read(f[0], 99).decode())
try: os.write(f[0], b'x'); print('WROTE')
except OSError: print('read only')
print(json.dumps(call(call='open_url', url='file:///etc/passwd')[0])); print(json.dumps(call(call='notify', title='x')[0])); print(json.dumps(call(call='nonsense')[0]))
'''
    (W / 'secret.txt').write_text('chosen'); answer(str(W / 'secret.txt')); d, _ = app('files', body=api); r = run('--dev', d); o = r.stdout.splitlines()
    check('a chosen file arrives as a read-only handle', len(o) == 6 and o[1] == '{"ok": "secret.txt"} chosen' and o[2] == 'read only', r)
    check('wrong calls get an error with a fix', all('"fix"' in l for l in o[3:]), o)

    answer('allow'); run('--set', 'com.example.probe.dev', 'sandbox', 'off'); r = run('--dev', W / 'probe'); check('an app being made always stays in the sandbox', 'home folder: blocked' in r.stdout, r)
finally:
    victim.kill(); shutil.rmtree(W, ignore_errors=True)
print('FAILED' if bad else 'all good', bad or ''); sys.exit(bool(bad))
