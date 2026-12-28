#!/bin/bash
# make.sh film|reel SONG.mp3 OUT.mp4 [WORKDIR]: a whole film at 60 frames a second.
#   film: 3840x2160, 67 s        reel: 2160x3840 for Shorts/Reels, 49 s
# Drawn in pieces of 4 seconds; finished pieces are kept in WORKDIR, so it can be started again.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")"); kind=$1; song=$2; out=$3; w=${4:-$(mktemp -d)}; P=4; mkdir -p "$w"
case $kind in film) export SIZE=1920x1080; LEN=67.2; FROM=20.62; FADE="afade=t=out:st=62.7:d=4.5:curve=qsin";;
  reel) export SIZE=1080x1920; LEN=48.8; FROM=34.334; FADE="afade=t=out:st=45.4:d=3.4:curve=qsin";; *) echo "film or reel"; exit 1;; esac
piece() { local i=$1 a b n; a=$((i*P)); b=$(python3 -c "print(min($a+$P,$LEN))"); [ -f "$w/$i.mkv" ] && return
  python3 "$here/render.py" "file://$here/$kind.html" "$w/f$i" 60 "${JOBS:-9}" "$a" "$b"
  n=$(python3 -c "print(round($b*60)-$a*60)"); [ "$(ls "$w/f$i"/*.png | wc -l)" = "$n" ]
  ffmpeg -v error -y -framerate 60 -start_number $((a*60)) -i "$w/f$i/%05d.png" -vf "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p" -c:v libx264 -preset medium -crf 8 -threads 8 "$w/$i.tmp.mkv"
  mv "$w/$i.tmp.mkv" "$w/$i.mkv"; rm -rf "$w/f$i"; echo "piece $i done"; }
n=$(python3 -c "import math;print(math.ceil($LEN/$P))")
export -f piece; export w here P LEN kind; seq 0 $((n-1)) | xargs -P2 -I{} bash -euo pipefail -c 'piece {}'
for i in $(seq 0 $((n-1))); do echo "file '$w/$i.mkv'"; done > "$w/list"
ffmpeg -v error -y -f concat -safe 0 -i "$w/list" -ss $FROM -t $LEN -i "$song" -map 0:v -map 1:a -af "afade=t=in:d=0.25,$FADE,alimiter=limit=0.95:level=false" \
  -c:v libx264 -preset slow -crf 15 -profile:v high -pix_fmt yuv420p -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv -c:a aac -b:a 320k -movflags +faststart -t $LEN "$out"
