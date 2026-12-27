#!/bin/sh
# As root in a build VM over the PC image, with this folder and Debian's nautilus
# source (orig, debian, dsc) in /mnt/in: Files with MAN's patch, in Debian's package.
# Output: /mnt/in/out/nautilus_VERSIONman1_amd64.deb
set -ex
export DEBIAN_FRONTEND=noninteractive
V=$(dpkg-query -W -f '${Version}' nautilus | sed 's/^[0-9]*://; s/man[0-9]*$//')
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
mkdir -p /w; cd /w; apt-get download "nautilus=*$V*" || apt-get download nautilus
apt-get -y -o Acquire::Retries=5 -o Dpkg::Options::=--force-confold build-dep /mnt/in/nautilus_*.dsc
mkdir src; tar -xf /mnt/in/nautilus_*.orig.tar.xz -C src --strip-components=1; cd src
patch -p1 < /mnt/in/man-satchels.patch
meson setup /w/b --prefix=/usr --libdir=lib/x86_64-linux-gnu --buildtype=plain -Dc_args=-O2 -Dcloudproviders=disabled -Dselinux=enabled -Dtests=none -Dintrospection=false
ninja -C /w/b src/nautilus
strip -o /w/nautilus /w/b/src/nautilus
D=$(ls /w/nautilus_*.deb); dpkg-deb -R $D /w/p; install -m755 /w/nautilus /w/p/usr/bin/nautilus
B=$(dpkg-deb -f $D Version); sed -i "s/^Version: .*/Version: ${B}man1/" /w/p/DEBIAN/control
(cd /w/p; find usr -type f -print0 | sort -z | xargs -0 md5sum > DEBIAN/md5sums)
mkdir -p /mnt/in/out; dpkg-deb --root-owner-group -Zxz -b /w/p "/mnt/in/out/nautilus_$(echo $B | sed 's/^[0-9]*://')man1_amd64.deb"
ldd /w/nautilus | grep "not found" || true
