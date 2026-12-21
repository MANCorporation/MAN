#!/bin/bash
# In the ARM64 builder: MAN Setup 3.22.1 (registers with GDM at once, no login screen over it)
export DEBIAN_FRONTEND=noninteractive LC_ALL=C.UTF-8
mkdir -p /mnt/a /mnt/m
for d in a:vdb m:vdc; do
    T=/mnt/${d%%:*}
    mountpoint -q $T || mount /dev/${d##*:} $T
    mountpoint -q $T/dev || { mount --bind /dev $T/dev && mount -t devpts devpts $T/dev/pts && mount -t proc proc $T/proc && mount -t sysfs sys $T/sys; }
done
for T in /mnt/a /mnt/m; do
    echo "== $T"
    mkdir -p $T/var/cache/man-t18 && cp /mnt/share/t18/*.deb $T/var/cache/man-t18/
    chroot $T sh -c "
      dpkg -i /var/cache/man-t18/*.deb >/tmp/t18-dpkg.log 2>&1; echo DPKG=\$?; grep -i 'error\|depends' /tmp/t18-dpkg.log | head -5
      dpkg-query -W man-installer man-system-tools marquee; tail -1 /usr/share/wayland-sessions/man-oobe.desktop; which gdbus
      ls -l /etc/systemd/system/multi-user.target.wants/ | grep -c 'keyd\|man-keysd'
      ls /usr/share/locale/de/LC_MESSAGES/ | grep -c 'man-settings\|man-installer'
      ldd /usr/bin/gnome-control-center /usr/bin/man-installer /usr/bin/keyd.rvaiya | grep -c 'not found'
      dpkg --audit | wc -l; df -h / | tail -1"
    rm -rf $T/var/cache/man-t18 $T/tmp/t18-dpkg.log
done
sleep 2; sync
for T in /mnt/a /mnt/m; do umount $T/sys $T/proc $T/dev/pts $T/dev || { sleep 3; umount $T/dev; }; umount $T; done
e2fsck -fn /dev/vdb 2>&1 | tail -1; e2fsck -fn /dev/vdc 2>&1 | tail -1
echo T18 DONE
