#!/bin/bash
# freshvm.sh: rebuild man-desktop-shell, boot a fresh overlay of user-glass with it, wait for the desktop.
SP=/tmp/claude-1000/s/518335133404/scratchpad; G=$SP/glass
cd ~/Documents/MANRUST/src/man-desktop && python3 build.py $SP/upstream debs/man-desktop-shell_1.8_all.deb | tail -1 && cp debs/man-desktop-shell_1.8_all.deb $G/new.deb
cd ~/Documents/MANRUST/dev-tools/vm
timeout 10 python3 -I ser.py gl.dbg "poweroff -f" 3 >/dev/null 2>&1; [ -f $SP/gl.pid ] && while kill -0 $(cat $SP/gl.pid) 2>/dev/null; do sleep 1; done
rm -f $SP/gl.qcow2; qemu-img create -q -f qcow2 -F qcow2 -b $HOME/Documents/MANRUST/lfs/.vmtest/user-glass.qcow2 $SP/gl.qcow2; rm -f gl.*
GLQ=""; if [ -n "$GL" ]; then export VGA="-vga none" DISP=egl-headless; GLQ="-device virtio-vga-gl -vnc unix:$PWD/gl.vnc"; fi
EXTRA="systemd.debug_shell=ttyS1 systemd.unit=multi-user.target" EXTRAQ="$GLQ -smp 8 -m 8192 -nic user,model=virtio-net-pci -device qemu-xhci -device usb-tablet -qmp unix:$PWD/gl.qmp,server,nowait -virtfs local,path=$G,mount_tag=glass,security_model=none" setsid ./boot.sh $SP/gl.qcow2 ../../lfs/boot/vmlinuz-7.3-rc7 gl </dev/null > $SP/gl.log 2>&1 &
echo $! > $SP/gl.pid
for i in $(seq 40); do sleep 3; python3 -I ser.py gl.dbg "echo READY-\$((6*7))" 2 2>/dev/null | grep -q READY-42 && break; done
timeout 100 python3 -I ser.py gl.dbg "mkdir -p /mnt/glass; mount -t 9p -o trans=virtio glass /mnt/glass; dpkg -i /mnt/glass/*.deb >/dev/null 2>&1; echo DPKG=\$?; runuser -u MANInstaller -- dbus-run-session gsettings set org.gnome.desktop.session idle-delay 0; systemctl isolate graphical.target" 90 | grep DPKG
until timeout 10 python3 -I ser.py gl.dbg "pgrep -u MANInstaller gnome-shell >/dev/null && echo SHELL-UP" 3 2>/dev/null | grep -q "^SHELL-UP"; do sleep 5; done; sleep 35
timeout 15 python3 -I ser.py gl.dbg "pkill -f man-installer; journalctl -b _COMM=gnome-shell | grep -iE 'JS ERROR|TypeError|man-bar|launcher' | tail -5; echo" 8 | grep -v "^<" | tail -6
timeout 15 python3 -I ser.py gl.dbg "runuser -u MANInstaller -- env DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1001/bus gsettings set org.gnome.desktop.input-sources sources \"[('xkb','us')]\"; echo KB-OK" 8 | grep -c KB-OK
