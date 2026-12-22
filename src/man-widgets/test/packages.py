#!/usr/bin/env python3
"""packages.py: hostile and broken .widget files; man-widget must refuse them all and leave nothing behind."""
import json, os, stat, subprocess, sys, tempfile, zipfile
from pathlib import Path
TOOL = Path(__file__).resolve().parent.parent / 'host/man-widget'
work = Path(tempfile.mkdtemp()); env = dict(os.environ, XDG_DATA_HOME=str(work / 'data'), DBUS_SESSION_BUS_ADDRESS='unix:path=/nonexistent')
OK = {'api': 1, 'id': 'com.test.good', 'name': 'Good', 'version': '1'}
def make(name, info=OK, extra=(), raw=None):
    p = work / f'{name}.widget'
    if raw is not None:
        p.write_bytes(raw); return p
    with zipfile.ZipFile(p, 'w', zipfile.ZIP_DEFLATED) as z:
        z.writestr('widget.json', info if isinstance(info, str) else json.dumps(info)); z.writestr('index.html', 'hi')
        for n, data in extra: z.writestr(n, data)
    return p
def run(*a): return subprocess.run([sys.executable, '-I', TOOL, *map(str, a)], env=env, capture_output=True, text=True, timeout=60)
link = zipfile.ZipInfo('evil'); link.external_attr = (stat.S_IFLNK | 0o777) << 16
cases = {
    'parent': make('parent', extra=[('../escape.txt', 'x')]), 'deep-parent': make('deep', extra=[('a/../../escape.txt', 'x')]),
    'absolute': make('absolute', extra=[('/tmp/man-escape.txt', 'x')]), 'backslash': make('backslash', extra=[('..\\escape', 'x')]),
    'symlink': make('symlink', extra=[(link, '/etc/passwd')]), 'bomb': make('bomb', extra=[('zeros', b'\0' * (21 << 20))]),
    'many files': make('many', extra=[(f'f{i}', '') for i in range(2100)]), 'not a zip': make('notzip', raw=b'hello'),
    'bad json': make('badjson', info='{'), 'id with a path': make('idpath', info={**OK, 'id': '../../x'}),
    'capital id': make('capital', info={**OK, 'id': 'Com.Test'}), 'newer api': make('api', info={**OK, 'api': 2}),
    'unknown permission': make('perm', info={**OK, 'permissions': {'files': True}}), 'any website': make('any', info={**OK, 'permissions': {'network': ['*']}}),
    'csp in host': make('csp', info={**OK, 'permissions': {'network': ["a.com; script-src *"]}}), 'main outside': make('main', info={**OK, 'main': '../../etc/passwd'}),
    'settings': make('settings', info={**OK, 'settings': [{'key': 'a', 'type': 'command', 'label': 'x'}]}), 'number as name': make('num', info={**OK, 'name': 5}),
}
bad = 0
for name, p in cases.items():
    r = run('install', p); fine = r.returncode == 1 and 'Traceback' not in r.stderr
    bad += not fine; print('ok  ' if fine else 'FAIL', name, '→', (r.stderr or r.stdout).strip().splitlines()[-1][:90])
left = [str(f) for f in work.rglob('*') if f.is_file() and f.suffix != '.widget']
bad += bool(left) or Path('/tmp/man-escape.txt').exists(); print('left behind:', left or 'nothing')
r = run('install', make('good', extra=[('a/b.js', '1')])); d = work / 'data/man-widgets/widgets/com.test.good'
good = r.returncode == 0 and (d / 'a/b.js').is_file(); bad += not good; print('ok  ' if good else 'FAIL', 'a good one installs')
r = run('remove', 'com.test.good'); bad += d.exists(); print('ok  ' if not d.exists() else 'FAIL', 'and goes away')
run('new', work / 'My Thing'); r = subprocess.run([sys.executable, '-I', TOOL, 'pack', work / 'My Thing'], cwd=work, env=env, capture_output=True, text=True); print('ok  ' if r.returncode == 0 else 'FAIL', r.stdout.strip() or r.stderr); bad += r.returncode != 0
sys.exit(1 if bad else 0)
