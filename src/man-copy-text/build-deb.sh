#!/bin/bash
# build-deb.sh: debs/man-copy-text_VERSION_all.deb. The button in the screenshot tool, the shortcut and
# the notification are in man-desktop/man-look/copytext.js; words in man-widgets/locales.
set -e
cd "$(dirname "$0")"; V=${1:-1.1}; R=$(mktemp -d); trap 'rm -rf "$R"' EXIT
install -Dm755 man-copy-text $R/usr/libexec/man/man-copy-text
install -Dm644 languages.json $R/usr/share/man-copy-text/languages.json
install -Dm644 com.man.CopyText.desktop $R/usr/share/applications/com.man.CopyText.desktop
install -Dm644 com.man.CopyText.svg $R/usr/share/icons/hicolor/scalable/apps/com.man.CopyText.svg
python3 ../man-widgets/desktop-names.py $R/usr/share/applications/com.man.CopyText.desktop
mkdir -p $R/DEBIAN debs; chmod -R u=rwX,go=rX $R
cat > $R/DEBIAN/control <<C
Package: man-copy-text
Version: $V
Architecture: all
Maintainer: MAN Developers <dev@man.local>
Section: gnome
Priority: optional
Depends: tesseract-ocr, python3:any, python3-gi, gir1.2-gdkpixbuf-2.0, libglib2.0-bin
Description: Copy Text: copies the text in a picture or on the screen
 Reads the text on this computer; nothing is sent anywhere.
C
dpkg-deb --root-owner-group -Zxz -b $R debs/man-copy-text_${V}_all.deb
