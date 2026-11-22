#!/bin/bash
# run-as-ann.sh CMD... : start a program in Ann's GNOME session
exec systemd-run --uid=1000 --gid=1000 --setenv=XDG_RUNTIME_DIR=/run/user/1000 --setenv=WAYLAND_DISPLAY=wayland-0 --setenv=DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus --setenv=HOME=/home/ann --collect --quiet "$@"
