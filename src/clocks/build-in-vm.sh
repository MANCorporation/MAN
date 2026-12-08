#!/bin/sh
# Run as root inside the build VM (src shared at /mnt/src): builds MAN's Clocks debs into /mnt/src/clocks/debs.
set -e
rm -rf /w/clocks && mkdir -p /w/clocks && cd /w/clocks
cp /mnt/src/clocks/gnome-clocks_51.0* .
dpkg-source -x gnome-clocks_51.0-1.dsc src >/dev/null
cd src
mkdir -p debian/patches
cp /mnt/src/clocks/man-clocks-bar-state.patch debian/patches/
echo man-clocks-bar-state.patch >> debian/patches/series
{ printf 'gnome-clocks (51.0-1man1) unstable; urgency=medium\n\n  * MAN: tell the MAN Bar about running timers and the stopwatch (D-Bus com.man.Clocks1).\n\n -- MAN Developers <dev@man.local>  %s\n\n' "$(date -R)"; cat debian/changelog; } > debian/changelog.new
mv debian/changelog.new debian/changelog
DEB_BUILD_OPTIONS="nocheck parallel=8" dpkg-buildpackage -b -uc -us > /w/clocks/build.log 2>&1
mkdir -p /mnt/src/clocks/debs
cp /w/clocks/*.deb /mnt/src/clocks/debs/
