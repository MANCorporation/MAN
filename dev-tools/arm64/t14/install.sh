#!/bin/bash
# In the ARM64 builder: into the ARM (vdb) and Apple (vdc) images: man-desktop-shell 1.10
# (MAN Bar pills, MAN Cursors), MAN's Clocks if built, console-setup (keyboard layout at the
# disk-unlock prompt, GitHub issue #2) and, Apple only, alsa-ucm-conf-asahi (sound, issue #1).
# Debian packages come from the snapshot that matches the images (2026-11-01).
export DEBIAN_FRONTEND=noninteractive LC_ALL=C.UTF-8
SNAP='deb [check-valid-until=no trusted=yes] https://snapshot.debian.org/archive/debian/20261101T000000Z/ sid main'
mkdir -p /mnt/a /mnt/m
for d in a:vdb m:vdc; do
    T=/mnt/${d%%:*}
    mountpoint -q $T || mount /dev/${d##*:} $T
    mountpoint -q $T/dev || { mount --bind /dev $T/dev && mount -t devpts devpts $T/dev/pts && mount -t proc proc $T/proc && mount -t sysfs sys $T/sys; }
done
for T in /mnt/a /mnt/m; do
    echo "== $T"
    extra=console-setup; [ $T = /mnt/m ] && extra="$extra alsa-ucm-conf-asahi"
    mkdir -p $T/var/cache/man-t14 && cp /mnt/share/t14/*.deb $T/var/cache/man-t14/
    mount --bind /etc/resolv.conf $T/etc/resolv.conf
    chroot $T sh -c "
      dpkg -i /var/cache/man-t14/*.deb >/tmp/t14-dpkg.log 2>&1; echo DPKG=\$?
      mkdir -p /root/t14-apt; mv /etc/apt/sources.list.d/* /root/t14-apt/
      echo '$SNAP' > /etc/apt/sources.list.d/t14-snap.list
      cp /etc/default/keyboard /tmp/kb.t14 2>/dev/null
      echo 'keyboard-configuration keyboard-configuration/layoutcode string us' | debconf-set-selections
      apt-get -o Acquire::Check-Valid-Until=false update -qq 2>&1 | tail -2
      apt-get install -y $extra keyboard-configuration >/tmp/t14-apt.log 2>&1; echo APT=\$?; tail -3 /tmp/t14-apt.log
      [ -f /tmp/kb.t14 ] && cp /tmp/kb.t14 /etc/default/keyboard
      rm /etc/apt/sources.list.d/t14-snap.list; mv /root/t14-apt/* /etc/apt/sources.list.d/; rmdir /root/t14-apt
      apt-get update -qq >/dev/null 2>&1; apt-get clean
      sed -i 's/^KEYMAP=n/KEYMAP=y/' /etc/initramfs-tools/initramfs.conf; grep ^KEYMAP /etc/initramfs-tools/initramfs.conf
      dpkg-query -W man-desktop-shell gnome-clocks console-setup keyboard-configuration alsa-ucm-conf-asahi 2>&1
      dpkg --audit | wc -l; df -h / | tail -1"
    umount $T/etc/resolv.conf
    rm -rf $T/var/cache/man-t14
done
echo T14 DONE
