#!/bin/bash
# build-deb.sh [VERSION]: debs/man-satchel_VERSION_ARCH.deb. GTK development files: dev-tools/vm/buildenv.sh.
set -e
cd "$(dirname "$0")"; V=${1:-0.1.0}; A=$(dpkg --print-architecture); D=$(mktemp -d); trap 'rm -rf "$D"' EXIT
cargo build --release -p satchel-runtime
(. ../../dev-tools/vm/buildenv.sh; CARGO_TARGET_DIR=target/gtk cargo build --release -p satchel-ask)
install -d $D/DEBIAN $D/usr/{bin,libexec/man,lib/systemd/user/graphical-session.target.wants,share/{mime/packages,icons/hicolor/scalable/mimetypes}}
install -m755 target/release/satchel-run $D/usr/bin/
install -m755 target/gtk/release/satchel-ask data/satchel-sidebar $D/usr/libexec/man/
install -m644 data/satchel-folder.service $D/usr/lib/systemd/user/
ln -s ../satchel-folder.service $D/usr/lib/systemd/user/graphical-session.target.wants/
install -m644 data/satchel.xml $D/usr/share/mime/packages/
install -m644 data/application-vnd.man.satchel.svg $D/usr/share/icons/hicolor/scalable/mimetypes/
cat > $D/DEBIAN/control <<C
Package: man-satchel
Version: $V
Architecture: $A
Maintainer: MAN Developers <dev@man.local>
Section: gnome
Priority: optional
Depends: bubblewrap (>= 0.8), libgtk-4-1 (>= 4.16), libadwaita-1-0 (>= 1.6), libnotify-bin, libglib2.0-bin, xdg-utils, python3:any
Description: Satchels, MAN's sandboxed apps
 Runs .satch apps in a sandbox, asks the user what they may do, and keeps the
 apps in step with the Satchels folder.
C
mkdir -p debs; dpkg-deb --root-owner-group -Zxz -b $D debs/man-satchel_${V}_$A.deb
