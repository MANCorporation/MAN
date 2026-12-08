#!/bin/bash
# reinstall.sh: put the newest debs from $SP/bar-debs into the running bar test VM and restart the desktop.
cd ~/Documents/MANRUST/dev-tools/vm
timeout 60 python3 -I ser.py bf.dbg "pkill -f mpris-mock; dpkg -i /mnt/debs/*.deb >/tmp/dpkg.log 2>&1; echo DPKG=\$?; systemctl restart gdm" 50 | grep DPKG
sleep 5; until timeout 10 python3 -I ser.py bf.dbg "pgrep -u alex gnome-shell >/dev/null && echo SHELL-UP" 3 2>/dev/null | grep -q "^SHELL-UP"; do sleep 3; done; sleep 20
timeout 15 python3 -I ser.py bf.dbg "journalctl -b _COMM=gnome-shell --since -2min | grep -iE 'JS ERROR|TypeError|man-bar|pills|Ignoring' | tail -6; echo" 8 | grep -v "^<" | tail -7
