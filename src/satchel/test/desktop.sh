#!/bin/bash
# desktop.sh WORK SCRIPT: a hidden GNOME desktop with its own home and settings; SCRIPT gets shot NAME.
# Everything (also the settings service the bus starts) must get the test's HOME, so the whole bus is
# started in an empty environment: otherwise it writes into the real user's settings.
W=$(realpath "$1"); mkdir -p "$W/home" "$W/rt"; chmod 700 "$W/rt"
if [ "$3" != inside ]; then
  exec env -i HOME="$W/home" XDG_RUNTIME_DIR="$W/rt" XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=GNOME PATH="$PATH" LANG=C.UTF-8 USER="$USER" SIZE="${SIZE:-1000x720}" LOOK="${LOOK:-prefer-dark}" \
    timeout 60 dbus-run-session -- "$0" "$1" "$2" inside
fi
gsettings set org.gnome.desktop.interface color-scheme "${LOOK:-prefer-dark}"
gsettings set org.gnome.shell welcome-dialog-last-shown-version "'999'"
gnome-shell --headless --unsafe-mode --virtual-monitor $SIZE --wayland-display satch-0 --no-x11 > "$W/shell.log" 2>&1 & G=$!
for i in $(seq 80); do [ -S "$XDG_RUNTIME_DIR/satch-0" ] && break; sleep .25; done; sleep 3
export WAYLAND_DISPLAY=satch-0
shell() { gdbus call --session -d org.gnome.Shell -o /org/gnome/Shell -m org.gnome.Shell.Eval "$1"; }
shot() { gdbus call --session -d org.gnome.Shell.Screenshot -o /org/gnome/Shell/Screenshot -m org.gnome.Shell.Screenshot.Screenshot false false "$W/$1.png" > /dev/null; }
shell 'Main.overview.hide()' > /dev/null; sleep 1
. "$2"
kill $G
