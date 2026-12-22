#!/bin/bash
# t19-install.sh DEBDIR... -- DISK...: what TEST 13 adds, into image disks, from a build machine
# (ARM64 builder: vdb = ARM, vdc = Apple; PC: any x86 VM with the image as vdb).
# man-desktop-shell 1.14, man-widgets, man-copy-text (+ tesseract), man-security-updates
# (+ debsecan, python3-apt), Settings man25, MAN programs 3.23.0, Verse 0.3.0.
export DEBIAN_FRONTEND=noninteractive LC_ALL=C.UTF-8
debs=(); while [ "$1" != -- ]; do debs+=("$1"); shift; done; shift
for disk; do
    T=/mnt/t-$disk; mkdir -p $T
    mountpoint -q $T || mount /dev/$disk $T
    mount --bind /dev $T/dev; mount -t devpts devpts $T/dev/pts; mount -t proc proc $T/proc; mount -t sysfs sys $T/sys
    echo "== $disk"
    c=$T/var/cache/man-t19; mkdir -p $c; for d in "${debs[@]}"; do cp "$d"/*.deb $c/; done
    before=$(chroot $T df -m / | awk 'END{print $3}')
    chroot $T sh -c "
      dpkg -i /var/cache/man-t19/*.deb >/tmp/t19.log 2>&1; echo DPKG=\$?; grep -iE 'error|depends|warning' /tmp/t19.log | head -12
      dpkg-query -W man-desktop-shell man-widgets man-copy-text man-security-updates gnome-control-center man-installer marquee verse tesseract-ocr debsecan
      ls /etc/systemd/system/timers.target.wants | grep man-sec
      for b in gnome-control-center man-installer tesseract marquee verse; do f=\$(command -v \$b) && ldd \$f 2>/dev/null | grep 'not found' | sed \"s|^|\$b: |\"; done
      python3 -c 'import apt_pkg, gi; gi.require_version(\"WebKit2\", \"4.1\"); print(\"python ok\")'
      tesseract --list-langs | tail -n +2 | tr '\n' ' '; dpkg --audit | wc -l"
    rm -rf $c $T/tmp/t19.log
    echo "MB used: $before -> $(chroot $T df -m / | awk 'END{print $3, "free", $4}')"
    sync; sleep 2; umount $T/sys $T/proc $T/dev/pts $T/dev || { sleep 3; umount $T/dev; }; umount $T
    e2fsck -fn /dev/$disk >/dev/null 2>&1; echo "fsck-$disk=$?"
done
echo T19 DONE
