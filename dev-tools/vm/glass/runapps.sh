#!/bin/bash
# runapps.sh OUTDIR: screenshot apps in VM gl
cd ~/Documents/MANRUST/dev-tools/vm; O=$1; mkdir -p $O; n=0
for c in ${APPS:-nautilus}; do
  n=$((n+1)); timeout 10 python3 -I ser.py gl.dbg "systemd-run --user --machine=MANInstaller@ --unit=a$n-\$RANDOM --setenv=XDG_CURRENT_DESKTOP=GNOME $c >/dev/null 2>&1; echo" 5 >/dev/null
  sleep 10; python3 shot.py gl.mon $O/a$n.png
  timeout 10 python3 -I ser.py gl.dbg "systemctl --user --machine=MANInstaller@ stop 'a$n-*'; flatpak kill com.mancorporation.Chess 2>/dev/null; echo" 8 >/dev/null; sleep 2
done
cd $O; for k in 0 1 2; do set -- $(ls a*.png | sort -V | sed -n "$((k*4+1)),$((k*4+4))p"); [ $# -lt 4 ] && set -- "$@" $(yes "$1" | head -$((4-$#))); ffmpeg -loglevel error -y -i $1 -i $2 -i $3 -i $4 -filter_complex "[0]scale=640:400[a];[1]scale=640:400[b];[2]scale=640:400[c];[3]scale=640:400[d];[a][b][c][d]xstack=inputs=4:layout=0_0|w0_0|0_h0|w0_h0" ../g$k.png; done
