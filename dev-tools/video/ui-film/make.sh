#!/bin/bash
# make.sh SONG.mp3 OUT.mp4 [WORKDIR]: the whole film in 3840x2160 at 60 frames a second.
# Drawn in pieces of 4 seconds; finished pieces are kept in WORKDIR, so it can be started again.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")"); song=$1; out=$2; w=${3:-$(mktemp -d)}; LEN=67.2; P=4; mkdir -p "$w"
piece() { local i=$1 a b n; a=$((i*P)); b=$(python3 -c "print(min($a+$P,$LEN))"); [ -f "$w/$i.mkv" ] && return
  python3 "$here/render.py" "file://$here/film.html" "$w/f$i" 60 "${JOBS:-9}" "$a" "$b"
  n=$(python3 -c "print(round($b*60)-$a*60)"); [ "$(ls "$w/f$i"/*.png | wc -l)" = "$n" ]
  ffmpeg -v error -y -framerate 60 -start_number $((a*60)) -i "$w/f$i/%05d.png" -vf "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p" -c:v libx264 -preset medium -crf 8 -threads 8 "$w/$i.tmp.mkv"
  mv "$w/$i.tmp.mkv" "$w/$i.mkv"; rm -rf "$w/f$i"; echo "piece $i done"; }
n=$(python3 -c "import math;print(math.ceil($LEN/$P))")
export -f piece; export w here P LEN; seq 0 $((n-1)) | xargs -P2 -I{} bash -euo pipefail -c 'piece {}'
for i in $(seq 0 $((n-1))); do echo "file '$w/$i.mkv'"; done > "$w/list"
ffmpeg -v error -y -f concat -safe 0 -i "$w/list" -ss 20.62 -t $LEN -i "$song" -map 0:v -map 1:a -af "afade=t=in:d=0.25,afade=t=out:st=62.7:d=4.5:curve=qsin,alimiter=limit=0.95:level=false" \
  -c:v libx264 -preset slow -crf 15 -profile:v high -pix_fmt yuv420p -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv -c:a aac -b:a 320k -movflags +faststart -t $LEN "$out"
