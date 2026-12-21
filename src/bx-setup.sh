#!/bin/sh
# Build VM (overlay of the PC image): apt at the image's GNOME 51 date (snapshot
# 20260923 sid, today's sid is too new) + trixie, then Settings' build
# dependencies, then a full build (gcc-build-in-vm.sh; output in src/out/).
set -x
export DEBIAN_FRONTEND=noninteractive
rm -f /etc/apt/sources.list.d/*.sources /etc/apt/preferences.d/man-debian
cat > /etc/apt/sources.list.d/build.sources <<S
Types: deb
URIs: http://snapshot.debian.org/archive/debian/20260923T000000Z
Suites: sid
Components: main
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg
Check-Valid-Until: no
S
apt-get -o Acquire::Retries=5 update
apt-get -y -o Acquire::Retries=5 -o Dpkg::Options::=--force-confold build-dep /mnt/src/gnome-control-center_51.0-1.dsc
echo DEPS-EXIT=$?
# MAN's profile pictures patch uses GStreamer (the camera): not in Debian's build dependencies.
apt-get -y install libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev
sh /mnt/src/gcc-build-in-vm.sh
echo BUILD-EXIT=$?
