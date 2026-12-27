#!/bin/sh
# build-in-vm.sh [DATE]: Files with MAN's patch, in Debian's package. As root, in a build VM
# over the PC image, or in the ARM64 builder's build chroot (DATE: the snapshot of
# Debian that the image was made from; PC 20260923, ARM64 20261101).
# Output: out/nautilus_VERSIONman2_ARCH.deb beside this script.
set -ex
export DEBIAN_FRONTEND=noninteractive LC_ALL=C.UTF-8
I=$(cd "$(dirname "$0")"; pwd); A=$(dpkg --print-architecture)
O="-o Acquire::Retries=5 -o Acquire::Check-Valid-Until=false -o Dpkg::Options::=--force-confold"
mkdir -p /w/naut/l; cd /w/naut
cat > l/build.sources <<S
Types: deb deb-src
URIs: http://snapshot.debian.org/archive/debian/${1:-20260923}T000000Z
Suites: sid
Components: main
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg
Check-Valid-Until: no
S
rm -f /etc/apt/sources.list /etc/apt/sources.list.d/* /etc/apt/preferences.d/man-debian; cp l/build.sources /etc/apt/sources.list.d/
apt-get $O update
rm -rf src b p ./*.deb; apt-get download nautilus; apt-get -y $O --allow-downgrades build-dep nautilus
apt-get $O source --download-only nautilus
mkdir src; tar -xf nautilus_*.orig.tar.xz -C src --strip-components=1; cd src
patch -p1 < "$I/man-satchels.patch"
meson setup /w/naut/b --prefix=/usr --libdir=lib/$(dpkg-architecture -qDEB_HOST_MULTIARCH) --buildtype=plain -Dc_args=-O2 -Dcloudproviders=disabled -Dselinux=enabled -Dtests=none -Dintrospection=false
ninja -C /w/naut/b src/nautilus; cd ..
D=$(ls nautilus_*.deb); dpkg-deb -R $D p; strip -o p/usr/bin/nautilus b/src/nautilus; chmod 755 p/usr/bin/nautilus
B=$(dpkg-deb -f $D Version); sed -i "s/^Version: .*/Version: ${B}man2/" p/DEBIAN/control
(cd p; find usr -type f -print0 | sort -z | xargs -0 md5sum > DEBIAN/md5sums)
mkdir -p "$I/out"; dpkg-deb --root-owner-group -Zxz -b p "$I/out/nautilus_$(echo $B | sed 's/^[0-9]*://')man2_$A.deb"
ldd p/usr/bin/nautilus | grep "not found" || true
echo NAUTILUS DONE
