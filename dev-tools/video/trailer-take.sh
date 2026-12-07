#!/bin/sh
# trailer-take.sh NAME F — start filming take NAME in the trailer VM with
# animations F times slower (GNOME Shell via /etc/film-slow, GTK apps via
# GTK_SLOWDOWN; a change of F restarts the session; the user's systemd
# manager outlives that restart, so the values are set in it directly). Then send commands with
#   say.py video/trailer/takes/NAME 'move 900 500' 'click' ... 'stop'
# (durations in final-video time; live.py stretches them by F).
set -e
R=$(cd "$(dirname "$0")/../.." && pwd); V=$R/video/trailer; NAME=$1; F=${2:-5}
sh_vm() { (cd "$R/dev-tools/vm" && timeout -s KILL 60 python3 -I ser.py "$V/T.dbg" "$1" "${2:-3}"); }
if ! sh_vm "cat /etc/film-slow" | tr -d "\r" | grep -qx "$F"; then
    sh_vm "echo $F > /etc/film-slow; echo GTK_SLOWDOWN=$F > /etc/environment.d/91-film-slow.conf; runuser -u alex -- env XDG_RUNTIME_DIR=/run/user/1002 systemctl --user set-environment GTK_SLOWDOWN=$F MUTTER_DEBUG_DISABLE_HW_CURSORS=1; systemctl restart gdm" >/dev/null
    sleep 70
    python3 "$R/dev-tools/vm/key.py" "$V/T.mon" esc; sleep 3
fi
T=$V/takes/$NAME; rm -rf "$T"; mkdir -p "$T"
cd "$R/dev-tools/video"
FILM_SLOW=$F setsid python3 live.py "$V/T.qmp" "$T" > "$T/live.log" 2>&1 &
sleep 2; echo "filming $NAME at slow $F"
