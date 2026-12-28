#!/bin/bash
# build-deb.sh [VERSION]: debs/man-satchel-store_VERSION_ARCH.deb; DEB_ARCH=arm64 for ARM64, on the PC.
# The review program is not in it: it only runs where the store's key is.
set -e
cd "$(dirname "$0")"; V=${1:-1.0.0}; A=${DEB_ARCH:-$(dpkg --print-architecture)}; D=$(mktemp -d); trap 'rm -rf "$D"' EXIT
if [ $A = arm64 ]; then
    (. ../../dev-tools/arm64/cross-env.sh; CARGO_TARGET_DIR=target/arm cargo build --release --target aarch64-unknown-linux-gnu -p satchel-shop)
    R=target/arm/aarch64-unknown-linux-gnu/release
else
    (. ../../dev-tools/vm/buildenv.sh; CARGO_TARGET_DIR=target/gtk cargo build --release -p satchel-shop)
    R=target/gtk/release
fi
install -d $D/DEBIAN $D/usr/{bin,lib/systemd/user/timers.target.wants,share/{applications,icons/hicolor}}
install -m755 $R/satchel-store $D/usr/bin/
install -m644 data/com.man.SatchelStore.desktop $D/usr/share/applications/
install -m644 data/satchel-store-check.{service,timer} $D/usr/lib/systemd/user/
ln -s ../satchel-store-check.timer $D/usr/lib/systemd/user/timers.target.wants/
cp -r --no-preserve=mode data/icons/hicolor/* $D/usr/share/icons/hicolor/   # drawn by dev-tools/icons3d
chmod -R go-w $D/usr/share
cat > $D/DEBIAN/control <<C
Package: man-satchel-store
Version: $V
Architecture: $A
Maintainer: MAN Developers <dev@man.local>
Section: gnome
Priority: optional
Depends: man-satchel (>= 0.5.0), libgtk-4-1 (>= 4.16), libadwaita-1-0 (>= 1.6), xdg-utils, ca-certificates
Description: Satchel Store, free apps for MAN
 Finds, installs and updates .satch apps that MAN Corporation has looked at.
C
mkdir -p debs; dpkg-deb --root-owner-group -Zxz -b $D debs/man-satchel-store_${V}_$A.deb
