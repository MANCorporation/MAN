#!/bin/bash
# make.sh BLENDER [FOLDER WITH FINISHED atelier.png satchel.png file.png]: draws the icons, every size in its place.
set -e; cd "$(dirname "$0")"; B=$1; M=$(cd ../..; pwd); A=$M/../atelier; K=$M/../satchel-sdk; W=${2:-$(mktemp -d)}
if [ -z "$2" ]; then
  [ -d cc0 ] || python3 -I fetch.py cc0
  for k in atelier satchel file; do "$B" -b --factory-startup --python icons.py -- $k 1024 420 "$PWD/cc0" "$W/$k.png" >"$W/$k.log" 2>&1 & done; wait
fi
put() { for n in 16 24 32 48 64 128 256 512; do mkdir -p "$2/${n}x$n/$3"; python3 -I png.py "$W/$1.png" "$2/${n}x$n/$3/$4.png" $n & done; }
put atelier "$A/data/icons/hicolor" apps com.mancorporation.Atelier
put satchel "$M/src/satchel/data/icons" apps satchel-app
put file "$M/src/satchel/data/icons" mimetypes application-vnd.man.satchel
wait
cp "$M/src/satchel/data/icons/512x512/apps/satchel-app.png" "$K/templates/icon.png"; cp "$K/templates/icon.png" "$K/examples/showcase/icon.png"
