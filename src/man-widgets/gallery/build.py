#!/usr/bin/env python3
"""build.py OUT: the widgets of the online gallery (mancorporation.com/widgets/), which the
widget gallery shows under Get More: one .widget file each, its icon, and index.json."""
import hashlib, json, pathlib, subprocess, sys
here = pathlib.Path(__file__).resolve().parent
out = pathlib.Path(sys.argv[1]).resolve(); out.mkdir(parents=True, exist_ok=True)
widgets = []
for folder in sorted(p for p in here.iterdir() if (p / 'widget.json').is_file()):
    info = json.loads((folder / 'widget.json').read_text())
    name = f"{info['id']}-{info['version']}"
    subprocess.run([sys.executable, here.parent / 'host/man-widget', 'pack', folder], cwd=out, check=True)
    entry = {k: info[k] for k in ('id', 'name', 'description', 'author', 'version')}
    entry |= {'file': f'{name}.widget', 'sha256': hashlib.sha256((out / f'{name}.widget').read_bytes()).hexdigest()}
    if 'icon' in info:
        entry['icon'] = f'{name}.svg'
        (out / entry['icon']).write_bytes((folder / info['icon']).read_bytes())
    entry['locales'] = {f.stem: {k: v for k, v in json.loads(f.read_text()).items() if k in (info['name'], info['description'])}
                        for f in sorted((folder / 'locales').glob('*.json'))}
    widgets.append(entry)
(out / 'index.json').write_text(json.dumps({'widgets': widgets}, ensure_ascii=False, indent=1))
print(len(widgets), 'widgets in', out)
