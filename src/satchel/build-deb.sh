#!/bin/bash
# build-deb.sh [VERSION]: debs/man-satchel_VERSION_ARCH.deb. GTK development files: dev-tools/vm/buildenv.sh.
# DEB_ARCH=arm64 build-deb.sh: for ARM64, on the PC (dev-tools/arm64/cross-env.sh).
set -e
cd "$(dirname "$0")"; V=${1:-0.4.0}; A=${DEB_ARCH:-$(dpkg --print-architecture)}; D=$(mktemp -d); trap 'rm -rf "$D"' EXIT
if [ $A = arm64 ]; then
    (. ../../dev-tools/arm64/cross-env.sh; CARGO_TARGET_DIR=target/arm cargo build --release --target aarch64-unknown-linux-gnu -p satchel-runtime -p satchel-ask)
    R=target/arm/aarch64-unknown-linux-gnu/release G=$R
else
    cargo build --release -p satchel-runtime
    (. ../../dev-tools/vm/buildenv.sh; CARGO_TARGET_DIR=target/gtk cargo build --release -p satchel-ask)
    R=target/release G=target/gtk/release
fi
install -d $D/DEBIAN $D/usr/{bin,libexec/man,lib/systemd/user/graphical-session.target.wants,share/{mime/packages,applications,thumbnailers,icons/hicolor/{scalable/places,symbolic/apps}}}
install -m755 $R/satchel-run $D/usr/bin/
install -m755 $G/satchel-ask $G/satchel-camera data/satchel-sidebar $D/usr/libexec/man/
install -m644 data/satchel-folder.service $D/usr/lib/systemd/user/
ln -s ../satchel-folder.service $D/usr/lib/systemd/user/graphical-session.target.wants/
install -m644 data/satchel.xml $D/usr/share/mime/packages/
cp -r --no-preserve=mode data/icons/* $D/usr/share/icons/hicolor/   # drawn by dev-tools/icons3d
chmod -R go-w $D/usr/share/icons
install -m644 data/folder-satchels.svg $D/usr/share/icons/hicolor/scalable/places/
install -m644 data/satchel-app-symbolic.svg $D/usr/share/icons/hicolor/symbolic/apps/
install -m644 data/folder-satchels-symbolic.svg $D/usr/share/icons/hicolor/scalable/places/
install -m644 data/com.man.Satchels.desktop $D/usr/share/applications/
install -m644 data/satchel.thumbnailer $D/usr/share/thumbnailers/
cat > $D/DEBIAN/control <<C
Package: man-satchel
Version: $V
Architecture: $A
Maintainer: MAN Developers <dev@man.local>
Section: gnome
Priority: optional
Depends: bubblewrap (>= 0.8), libgtk-4-1 (>= 4.16), libadwaita-1-0 (>= 1.6), libglib2.0-bin, xdg-utils, xdg-dbus-proxy, desktop-file-utils, pipewire-bin, libgstreamer1.0-0, gstreamer1.0-plugins-base, gstreamer1.0-plugins-good, python3:any
Description: Satchels, MAN's sandboxed apps
 Runs .satch apps in a sandbox, asks the user what they may do, and keeps the
 apps in step with the Satchels folder.
C
mkdir -p debs; dpkg-deb --root-owner-group -Zxz -b $D debs/man-satchel_${V}_$A.deb
