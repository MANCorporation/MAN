#!/bin/bash
# In the ARM64 builder: build MAN's GNOME Clocks (51.0-1man1) for arm64 in /root/buildenv,
# with build dependencies from the Debian snapshot that matches the images (2026-11-01).
set -euo pipefail
B=/root/buildenv; S=/mnt/share
mkdir -p $B/mnt/share; mountpoint -q $B/mnt/share || mount --bind $S $B/mnt/share
mountpoint -q $B/proc || mount -t proc proc $B/proc
cat > $B/root/clocks.sh <<'IN'
set -euo pipefail
export LC_ALL=C.UTF-8 DEBIAN_FRONTEND=noninteractive
mkdir -p /root/aptoff; mv /etc/apt/sources.list.d/* /root/aptoff/ 2>/dev/null || true
[ -f /etc/apt/sources.list ] && mv /etc/apt/sources.list /root/aptoff/sources.list.main || true
echo 'deb [check-valid-until=no trusted=yes] https://snapshot.debian.org/archive/debian/20261101T000000Z/ sid main' > /etc/apt/sources.list.d/snap.list
apt-get -o Acquire::Check-Valid-Until=false update -qq
rm -rf /w/clocks && mkdir -p /w/clocks && cd /w/clocks
cp /mnt/share/src/clocks/* .
dpkg-source -x gnome-clocks_51.0-1.dsc src >/dev/null
apt-get build-dep -y ./src > /w/clocks/bd.log 2>&1 || { tail -30 /w/clocks/bd.log; exit 1; }
cd src
mkdir -p debian/patches
cp ../man-clocks-bar-state.patch debian/patches/
echo man-clocks-bar-state.patch >> debian/patches/series
{ printf 'gnome-clocks (51.0-1man1) unstable; urgency=medium\n\n  * MAN: tell the MAN Bar about running timers and the stopwatch (D-Bus com.man.Clocks1).\n\n -- MAN Developers <dev@man.local>  %s\n\n' "$(date -R)"; cat debian/changelog; } > debian/changelog.new
mv debian/changelog.new debian/changelog
DEB_BUILD_OPTIONS="nocheck parallel=16" dpkg-buildpackage -B -uc -us > /w/clocks/build.log 2>&1 || { tail -40 /w/clocks/build.log; exit 1; }
cp /w/clocks/gnome-clocks_51.0-1man1_arm64.deb /mnt/share/t14/
rm /etc/apt/sources.list.d/snap.list
[ -f /root/aptoff/sources.list.main ] && mv /root/aptoff/sources.list.main /etc/apt/sources.list
mv /root/aptoff/* /etc/apt/sources.list.d/ 2>/dev/null || true
echo "CLOCKS DONE"
IN
chroot $B bash /root/clocks.sh
