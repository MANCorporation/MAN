#!/bin/bash
# t22-install.sh DEBDIR "10 TEST 15" BASE DISK...: TEST 15 is TEST 14 with a marquee that fits the MAN
# programs, so that apt and the automatic security updates work again. From a build machine, as t21.
export DEBIAN_FRONTEND=noninteractive LC_ALL=C.UTF-8
debs=$1 version=$2 base=$3; shift 3
for disk; do
    T=/mnt/t-$disk; mkdir -p $T; mount /dev/$disk $T
    mount --bind /dev $T/dev; mount -t devpts devpts $T/dev/pts; mount -t proc proc $T/proc; mount -t sysfs sys $T/sys
    echo "== $disk"; chroot $T apt-get check >/dev/null 2>&1 && echo "before: APT ok" || echo "before: APT broken"
    mkdir -p $T/var/cache/man-t22; cp "$debs"/*.deb $T/var/cache/man-t22/
    chroot $T sh -c "
      dpkg -i /var/cache/man-t22/*.deb >/tmp/t22.log 2>&1; echo DPKG=\$?; grep -iE 'error|depends|warning' /tmp/t22.log | head
      dpkg-query -W marquee man-system-tools man-installer man-security-updates man-satchel man-desktop-shell; dpkg --audit | wc -l
      apt-get check >/dev/null 2>&1 && echo 'after: APT ok' || { echo 'after: APT BROKEN'; apt-get check 2>&1 | tail -5; }
      man-set-version '$version' $base | tail -1; grep '^VERSION=' /usr/lib/os-release"
    rm -rf $T/var/cache/man-t22 $T/tmp/t22.log $T/var/log/journal/*/* 2>/dev/null
    sync; sleep 2; umount $T/sys $T/proc $T/dev/pts $T/dev || { sleep 3; umount $T/dev; }; umount $T
    e2fsck -fn /dev/$disk >/dev/null 2>&1; echo "fsck-$disk=$?"
done
echo T22 DONE
