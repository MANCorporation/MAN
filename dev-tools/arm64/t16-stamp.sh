#!/bin/bash
# In the ARM64 builder: stamp the ARM (vdb) and Apple (vdc) images: t16-stamp.sh "10 TEST 13" [10.10]
mkdir -p /mnt/a /mnt/m
for d in a:vdb m:vdc; do
    T=/mnt/${d%%:*}; mount /dev/${d##*:} $T
    mount --bind /dev $T/dev; mount -t proc proc $T/proc; mount -t sysfs sys $T/sys
    chroot $T sh -c "man-set-version '$1' ${2:-10.10} | tail -1; grep '^VERSION=' /usr/lib/os-release"
    rm -rf $T/var/log/journal/*/* 2>/dev/null
    sleep 1; umount $T/sys $T/proc $T/dev; umount $T
done
sync; for d in vdb vdc; do e2fsck -fn /dev/$d >/dev/null 2>&1; echo fsck-$d=$?; done
echo T16 DONE
