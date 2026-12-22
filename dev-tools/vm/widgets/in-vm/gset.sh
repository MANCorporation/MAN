U=$(id -u alex); G(){ runuser -u alex -- env DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$U/bus XDG_RUNTIME_DIR=/run/user/$U gsettings "$@"; }
. /mnt/debs/args.sh
journalctl -b _COMM=gnome-shell --since "-15s" --no-pager -o cat | grep -E "JS ERROR|disposed|No signal|man-widgets" | sort | uniq -c | head
