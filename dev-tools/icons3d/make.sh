#!/bin/bash
# Draws the realistic icons and puts every size in its place (about 5 minutes; THREADS each, three at once).
# make.sh [FOLDER WITH FINISHED atelier-big.rgba satchel-big.rgba file-big.rgba]
set -e; cd "$(dirname "$0")"; M=$(cd ../..; pwd); A=$M/../atelier; K=$M/../satchel-sdk; W=${1:-$(mktemp -d)}
T=${CARGO_TARGET_DIR:-$PWD/target}
if [ -z "$1" ]; then cargo build -q --release; for k in atelier satchel file; do THREADS=${THREADS:-7} nice "$T/release/icons3d" $k 1024 130 "$W/$k-big.rgba" & done; wait; fi
put() { for n in 16 24 32 48 64 128 256 512; do mkdir -p "$2/${n}x$n/$3"; python3 -I png.py "$W/$1-big.rgba" 1024 "$2/${n}x$n/$3/$4.png" $n & done; }
put atelier "$A/data/icons/hicolor" apps com.mancorporation.Atelier
put satchel "$M/src/satchel/data/icons" apps satchel-app
put file "$M/src/satchel/data/icons" mimetypes application-vnd.man.satchel
wait
cp "$M/src/satchel/data/icons/512x512/apps/satchel-app.png" "$K/templates/icon.png"; cp "$K/templates/icon.png" "$K/examples/showcase/icon.png"
