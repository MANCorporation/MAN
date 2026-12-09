#!/bin/sh
# Build VM (overlay of the PC image): build dependencies for Settings and Verse, at the image's versions.
set -x
export DEBIAN_FRONTEND=noninteractive
cd /tmp
apt-get -y -o Acquire::Retries=5 build-dep /mnt/src/gnome-control-center_51.0-1.dsc
V=2.52.6-1~deb13u1
apt-get -y -o Acquire::Retries=5 install libwebkit2gtk-4.1-dev=$V libjavascriptcoregtk-4.1-dev=$V gir1.2-webkit2-4.1=$V gir1.2-javascriptcoregtk-4.1=$V libgtk-3-dev pkg-config curl ca-certificates gcc dpkg-dev
curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
echo DEPS-EXIT=$?
