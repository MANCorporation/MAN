#!/bin/bash
# t20-initrd.sh DISK (in the ARM64 builder): rebuild the start-up file (initramfs) of the
# Apple image, so what changed since goes into it: the start-up screen (man-grub's postinst
# only rebuilds it on an installed MAN). zstd -19 once: the ISO must stay under GitHub's 2 GiB.
T=/mnt/i; mkdir -p $T; mount /dev/$1 $T
mount --bind /dev $T/dev; mount -t proc proc $T/proc; mount -t sysfs sys $T/sys
ls -l $T/boot/initrd.img-*
echo COMPRESSLEVEL=19 > $T/etc/initramfs-tools/conf.d/t20
chroot $T sh -c "update-initramfs -u -k all 2>&1 | tail -5; lsinitramfs /boot/initrd.img-* | grep -E 'plymouth/themes/|manlive$' | head -20; du -sh /var/cache/apt /var/lib/apt/lists /var/cache/* 2>/dev/null | sort -h | tail -4"
rm $T/etc/initramfs-tools/conf.d/t20
ls -l $T/boot/initrd.img-*
sync; sleep 1; umount $T/sys $T/proc $T/dev; umount $T; e2fsck -fn /dev/$1 >/dev/null 2>&1; echo fsck=$?
echo T20 DONE
