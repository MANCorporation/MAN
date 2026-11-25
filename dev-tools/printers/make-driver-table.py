#!/usr/bin/env python3
"""Make MAN's printer driver table: which Debian package has a driver for
which printer model. Run as root on a Debian/MAN system with CUPS running
and the driver packages installed (printer-driver-all, hplip,
openprinting-ppds, foomatic-db-compressed-ppds):
    make-driver-table.py OUT.json.gz
Entries: [package, make-and-model, MFG from the device ID, MDL from the device ID].
Drivers that come with CUPS itself (in every MAN) are left out.
Fix-up of an existing table:  make-driver-table.py --fix IN.json.gz OUT.json.gz"""
import glob, gzip, json, os, re, subprocess, sys

ALWAYS = {'cups', 'cups-common', 'cups-core-drivers', 'cups-filters', 'cups-filters-core-drivers', 'cups-daemon',
          'cups-ppdc', 'printer-driver-cups-pdf'}
# Data-only packages: install the driver package that uses them.
ALIASES = {'hplip-data': 'hplip', 'printer-driver-foo2zjs-common': 'printer-driver-foo2zjs'}

OWNERS = {}

def load_owners():
    for lst in glob.glob('/var/lib/dpkg/info/*.list'):
        pkg = os.path.basename(lst)[:-5].split(':', 1)[0]
        with open(lst, errors='replace') as f:
            for line in f:
                OWNERS.setdefault(line.rstrip('\n'), pkg)

def owner(path):
    return OWNERS.get(path) or OWNERS.get(os.path.realpath(path))

def package_of(name):
    if name in ('everywhere', 'raw') or name.startswith('driverless'):
        return None
    m = re.match(r'drv:///([^/]+)/', name)
    if m:
        for d in ('/usr/share/cups/drv/', '/usr/lib/cups/drv/'):
            if os.path.exists(d + m.group(1)):
                return owner(d + m.group(1))
        return None
    if name.startswith('lsb/usr/'):
        p = '/usr/share/ppd/' + name[len('lsb/usr/'):]
        return owner(p) if os.path.exists(p) else None
    if name.startswith('/'):
        return owner(name) if os.path.exists(name) else None
    m = re.match(r'([A-Za-z0-9_.+-]+):', name)
    if m:
        p = '/usr/lib/cups/driver/' + m.group(1)
        return owner(p) if os.path.exists(p) else None
    for d in ('/usr/share/ppd/', '/usr/share/cups/model/'):
        if os.path.exists(d + name):
            return owner(d + name)
    return None

def device_field(dev, *keys):
    for part in dev.split(';'):
        if ':' in part:
            k, v = part.split(':', 1)
            if k.strip().upper() in keys:
                return v.strip()
    return ''

if sys.argv[1] == '--fix':
    t = json.load(gzip.open(sys.argv[2], 'rt', encoding='utf-8'))
    fixed = sorted({(ALIASES.get(r[0], r[0]), *r[1:]) for r in t if ALIASES.get(r[0], r[0]) not in ALWAYS})
    with gzip.open(sys.argv[3], 'wt', encoding='utf-8') as f:
        json.dump([list(r) for r in fixed], f, ensure_ascii=False, separators=(',', ':'))
    print(len(fixed), 'entries')
    sys.exit(0)

load_owners()
out = subprocess.run(['lpinfo', '-l', '-m'], capture_output=True, text=True, check=True).stdout
rows, cur = [], {}
for line in out.splitlines() + ['Model:']:
    if line.startswith('Model:'):
        if cur.get('name'):
            rows.append(cur)
        cur = {}
        line = line[len('Model:'):]
    if '=' in line:
        k, v = line.split('=', 1)
        cur[k.strip()] = v.strip()

table, seen = [], set()
for r in rows:
    pkg = package_of(r['name'])
    pkg = ALIASES.get(pkg, pkg)
    if not pkg or pkg in ALWAYS:
        continue
    dev = r.get('device-id', '')
    mfg = device_field(dev, 'MFG', 'MANUFACTURER')
    mdl = device_field(dev, 'MDL', 'MODEL')
    key = (pkg, r.get('make-and-model', ''), mfg, mdl)
    if key in seen:
        continue
    seen.add(key)
    table.append(list(key))
table.sort()
with gzip.open(sys.argv[1], 'wt', encoding='utf-8') as f:
    json.dump(table, f, ensure_ascii=False, separators=(',', ':'))
pk = {}
for t in table:
    pk[t[0]] = pk.get(t[0], 0) + 1
print(len(table), 'entries;', ', '.join(f'{k} {v}' for k, v in sorted(pk.items(), key=lambda x: -x[1])))
