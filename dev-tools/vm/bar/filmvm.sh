#!/bin/bash
# filmvm.sh: test VM for the MAN Bar = throwaway overlay of the trailer filming VM (user alex,
# autologin, 1920x1080), with the newest man-desktop-shell and any debs in $SP/bar-debs.
SP=${SP:-/tmp/claude-1000/s/961004484911/scratchpad}; B=$SP/bar-debs; mkdir -p $B
P=~/Documents/MANRUST; cd $P/dev-tools/vm
cp $(ls $P/src/man-desktop/debs/man-desktop-shell_*_all.deb | sort -V | tail -1) $B/
timeout 10 python3 -I ser.py bf.dbg "poweroff -f" 3 >/dev/null 2>&1; [ -f $SP/bf.pid ] && while kill -0 $(cat $SP/bf.pid) 2>/dev/null; do sleep 1; done
rm -f $SP/bf.qcow2; qemu-img create -q -f qcow2 -F qcow2 -b $P/video/trailer/film.qcow2 $SP/bf.qcow2; rm -f bf.*
setsid qemu-system-x86_64 -machine q35 -m 8192 -smp 8 -enable-kvm -cpu host -kernel $P/lfs/boot/vmlinuz-7.3-rc7 \
  -append "root=/dev/vda rootwait rw console=ttyS0,115200 loglevel=3 quiet systemd.debug_shell=ttyS1 systemd.unit=multi-user.target" \
  -drive file=$SP/bf.qcow2,format=qcow2,if=virtio -device virtio-vga,xres=1920,yres=1080 -device qemu-xhci -device usb-tablet \
  -device virtio-keyboard-pci -display none -nic user,model=virtio-net-pci -device virtio-rng-pci \
  -virtfs local,path=$B,mount_tag=debs,security_model=none -virtfs local,path=$PWD/bar,mount_tag=bar,security_model=none \
  -serial file:$SP/bf.log -serial unix:$PWD/bf.dbg,server,nowait -monitor unix:$PWD/bf.mon,server,nowait -qmp unix:$PWD/bf.qmp,server,nowait \
  </dev/null >$SP/bf.qemu 2>&1 &
echo $! > $SP/bf.pid
for i in $(seq 40); do sleep 3; python3 -I ser.py bf.dbg "echo READY-\$((6*7))" 2 2>/dev/null | grep -q READY-42 && break; done
timeout 200 python3 -I ser.py bf.dbg "mkdir -p /mnt/debs /mnt/bar; mount -t 9p -o trans=virtio debs /mnt/debs; mount -t 9p -o trans=virtio bar /mnt/bar; dpkg -i /mnt/debs/*.deb >/tmp/dpkg.log 2>&1; echo DPKG=\$?; echo 1 > /etc/film-slow; rm -f /etc/environment.d/91-film-slow.conf; systemctl isolate graphical.target" 190 | grep DPKG
until timeout 10 python3 -I ser.py bf.dbg "pgrep -u alex gnome-shell >/dev/null && echo SHELL-UP" 3 2>/dev/null | grep -q "^SHELL-UP"; do sleep 5; done; sleep 30
timeout 15 python3 -I ser.py bf.dbg "id -u alex; journalctl -b _COMM=gnome-shell | grep -iE 'JS ERROR|TypeError|man-bar|pills|pixbuf' | tail -8; echo" 8 | grep -v "^<" | tail -10
