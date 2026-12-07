#!/bin/bash
# trailer-vm.sh: the VM the MAN trailer is filmed in. A throwaway overlay of the
# PC image (video/trailer/film.qcow2), 1920x1080, internet, kernel started
# directly; root shell on video/trailer/T.dbg, control on T.qmp / T.mon.
p=$(cd "$(dirname "$0")/../.." && pwd); d=$p/video/trailer
[ -f $d/film.qcow2 ] || qemu-img create -q -f qcow2 -F raw -b $p/lfs/.vmtest/test4.img $d/film.qcow2
exec qemu-system-x86_64 -machine q35 -m 12288 -smp 12 -enable-kvm -cpu host \
  -kernel $p/lfs/boot/vmlinuz-7.3-rc7 \
  -append "root=/dev/vda rootwait rw console=ttyS0,115200 loglevel=3 quiet systemd.debug_shell=ttyS1 ${EXTRA:-}" \
  -drive file=$d/film.qcow2,format=qcow2,if=virtio \
  -device virtio-vga,xres=1920,yres=1080 -device qemu-xhci -device usb-tablet -device virtio-keyboard-pci -display none \
  -nic user,model=virtio-net-pci -device virtio-rng-pci -audiodev none,id=a -device intel-hda -device hda-output,audiodev=a \
  -virtfs local,path=$d/share,mount_tag=share,security_model=none \
  -serial file:$d/T.log -serial unix:$d/T.dbg,server,nowait -monitor unix:$d/T.mon,server,nowait -qmp unix:$d/T.qmp,server,nowait
