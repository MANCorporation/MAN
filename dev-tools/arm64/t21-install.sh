#!/bin/bash
# t21-install.sh DEBDIR "10 TEST 14" BASE DISK...: what TEST 14 adds, into image disks, and the
# stamp; from a build machine (ARM64 builder: vdb = ARM, vdc = Apple; PC: an x86 VM, image = vdb).
# man-satchel 0.4.0, Settings man27, Files man2, man-desktop-shell 1.19, MAN programs 3.23.1, widgets
# 1.3, Copy Text 1.1, security updates 1.1. DEBDIR/apple: files only for the Apple image. Not Atelier, not the SDK.
export DEBIAN_FRONTEND=noninteractive LC_ALL=C.UTF-8
debs=$1 version=$2 base=$3; shift 3
for disk; do
    T=/mnt/t-$disk; mkdir -p $T
    mountpoint -q $T || mount /dev/$disk $T
    mount --bind /dev $T/dev; mount -t devpts devpts $T/dev/pts; mount -t proc proc $T/proc; mount -t sysfs sys $T/sys
    echo "== $disk"
    c=$T/var/cache/man-t21; mkdir -p $c; cp "$debs"/*.deb $c/
    if [ -d "$debs/apple" ] && [ -e $T/usr/libexec/man-apple-boot ]; then cp -r --no-preserve=mode,ownership "$debs/apple/." $T/ && echo "Apple files"; fi
    before=$(chroot $T df -m / | awk 'END{print $3}')
    chroot $T sh -c "
      dpkg -i /var/cache/man-t21/*.deb >/tmp/t21.log 2>&1; echo DPKG=\$?; grep -iE 'error|depends|warning' /tmp/t21.log | head -12
      dpkg-query -W man-desktop-shell man-satchel gnome-control-center nautilus man-system-tools man-installer man-widgets man-copy-text man-security-updates
      grep -c 'xml:lang=' /usr/share/polkit-1/actions/com.man.*.policy
      dpkg-query -W atelier satchel-sdk 2>&1 | head -2
      for b in /usr/bin/gnome-control-center /usr/bin/nautilus /usr/bin/satchel-run /usr/libexec/man/satchel-ask /usr/libexec/man/satchel-camera /usr/bin/bwrap; do ldd \$b | grep 'not found' | sed \"s|^|\$b: |\"; done
      ls -l /usr/lib/systemd/user/graphical-session.target.wants/satchel-folder.service
      satchel-run | head -1; dpkg --audit | wc -l; apt-get check >/dev/null 2>&1 && echo "APT ok" || { echo "APT BROKEN: security updates would stop"; apt-get check 2>&1 | tail -3; }
      man-set-version '$version' $base | tail -1; grep '^VERSION=' /usr/lib/os-release"
    rm -rf $c $T/tmp/t21.log $T/var/log/journal/*/* 2>/dev/null
    echo "MB used: $before -> $(chroot $T df -m / | awk 'END{print $3, "free", $4}')"
    sync; sleep 2; umount $T/sys $T/proc $T/dev/pts $T/dev || { sleep 3; umount $T/dev; }; umount $T
    e2fsck -fn /dev/$disk >/dev/null 2>&1; echo "fsck-$disk=$?"
done
echo T21 DONE
