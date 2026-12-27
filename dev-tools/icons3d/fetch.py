#!/usr/bin/env python3
"""fetch.py FOLDER: the CC0 parts icons.py is made from."""
import json, pathlib, sys, urllib.request
import gi; gi.require_version('GdkPixbuf', '2.0')
from gi.repository import GdkPixbuf
D = pathlib.Path(sys.argv[1])
get = lambda u: urllib.request.urlopen(urllib.request.Request(u, headers={"User-Agent": "asset-fetch/1.0"}), timeout=90).read()
files = lambda a: json.loads(get("https://api.polyhaven.com/files/" + a))
def put(p, u): p = D / p; p.parent.mkdir(parents=True, exist_ok=True); p.write_bytes(get(u)); return p
g = files("wooden_hammer_01")["gltf"]["4k"]["gltf"]; put("wooden_hammer_01/wooden_hammer_01.gltf", g["url"])
for k, v in g["include"].items(): put("wooden_hammer_01/" + k, v["url"])
f = files("brown_leather")
for k in ("Diffuse", "Rough", "Displacement"): put(f"brown_leather/{k.lower()}.jpg", f[k]["2k"]["jpg"]["url"])
put("hdri/studio_small_09.hdr", files("studio_small_09")["hdri"]["2k"]["hdr"]["url"])
s = put("blueprint.svg", "https://openclipart.org/download/286251")
GdkPixbuf.Pixbuf.new_from_file_at_size(str(s), 4096, 4096).savev(str(D / "blueprint.png"), "png", [], [])
