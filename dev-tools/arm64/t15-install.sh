#!/bin/bash
# In the ARM64 builder: into the ARM (vdb) and Apple (vdc) images: man-desktop-shell 1.11
# (the small player), Settings man22 (switches for the pills), Verse and the libav
# GStreamer plugin (AAC/M4A; its libraries are already in the images). No downloads.
export DEBIAN_FRONTEND=noninteractive LC_ALL=C.UTF-8
mkdir -p /mnt/a /mnt/m
for d in a:vdb m:vdc; do
    T=/mnt/${d%%:*}
    mountpoint -q $T || mount /dev/${d##*:} $T
    mountpoint -q $T/dev || { mount --bind /dev $T/dev && mount -t devpts devpts $T/dev/pts && mount -t proc proc $T/proc && mount -t sysfs sys $T/sys; }
done
for T in /mnt/a /mnt/m; do
    echo "== $T"
    mkdir -p $T/var/cache/man-t15 && cp /mnt/share/t15/*.deb $T/var/cache/man-t15/
    chroot $T sh -c "
      dpkg -i /var/cache/man-t15/*.deb >/tmp/t15-dpkg.log 2>&1; echo DPKG=\$?; grep -i 'error\|depends' /tmp/t15-dpkg.log | head -5
      dpkg-query -W man-desktop-shell gnome-control-center verse gstreamer1.0-libav
      ldd /usr/bin/verse /usr/lib/aarch64-linux-gnu/gstreamer-1.0/libgstlibav.so | grep -c 'not found'
      dpkg --audit | wc -l; df -h / | tail -1"
    rm -rf $T/var/cache/man-t15 $T/tmp/t15-dpkg.log
done
sleep 2; sync
for T in /mnt/a /mnt/m; do umount $T/sys $T/proc $T/dev/pts $T/dev || { sleep 3; umount $T/dev; }; umount $T; done
echo T15 DONE
