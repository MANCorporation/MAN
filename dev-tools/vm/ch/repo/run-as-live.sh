#!/bin/bash
# run-as-ann.sh CMD... : start a program in Ann's GNOME session
exec systemd-run --uid=1001 --gid=1001 --setenv=XDG_RUNTIME_DIR=/run/user/1001 --setenv=WAYLAND_DISPLAY=wayland-0 --setenv=DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1001/bus --setenv=HOME=/home/MANInstaller --collect --quiet "$@"
