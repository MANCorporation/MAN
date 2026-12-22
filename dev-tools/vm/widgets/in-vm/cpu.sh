U=$(id -u alex); G(){ runuser -u alex -- env DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$U/bus XDG_RUNTIME_DIR=/run/user/$U "$@"; }
m(){ sleep 2; t(){ cat /proc/$(pgrep -u alex -x gnome-shell | head -1)/stat | awk '{print $14+$15}'; }; h(){ for p in $(pgrep -u alex -f 'man-widgets-host|WebKitWebProcess|WebKitNetwork'); do awk '{print $14+$15}' /proc/$p/stat; done 2>/dev/null | awk '{s+=$1} END{print s+0}'; }
 a=$(t); c=$(h); sleep 5; b=$(t); d=$(h); echo "$1: shell $(( (b-a)*100/500 ))% of one core, widgets $(( (d-c)*100/500 ))%"; }

L=$(G gsettings get com.man.desktop.widgets layout); set_l(){ G gsettings set com.man.desktop.widgets layout "$1"; }
G gsettings set com.man.desktop.widgets reserve-space false
pkill -f mpris-mock; m "all, music stopped"
G gsettings set com.man.desktop.glass mode off; m "all, glass off"
G gsettings set com.man.desktop.glass mode on



