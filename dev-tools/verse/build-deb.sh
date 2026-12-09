#!/bin/bash
# build-deb.sh ARCH BINARY VERSE OUT.deb: MAN's package of Verse (MAN Corporation's music
# player, github.com/MANCorporation/Verse, a private repository: its code is not kept
# here). BINARY is target/release/verse built for ARCH (amd64 or arm64) against the
# image's libraries; VERSE is the checkout, for its icon and version.
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
arch=$1 bin=$2 src=$3 out=$4
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$src/Cargo.toml" | head -n1)-1man1
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
p=$work/pkg
install -Dm0755 "$bin" "$p/usr/bin/verse"
install -Dm0644 "$here/com.man.Verse.desktop" "$p/usr/share/applications/com.man.Verse.desktop"
install -Dm0644 "$src/assets/verse.svg" "$p/usr/share/icons/hicolor/scalable/apps/com.man.Verse.svg"
install -d "$p/usr/share/doc/verse"
printf 'Verse\nCopyright MAN Corporation. All rights reserved.\nThe MAN logo and design belong to MAN Corporation.\n' > "$p/usr/share/doc/verse/copyright"
size=$(du -sk "$p" | cut -f1)
install -d "$p/DEBIAN"
cat > "$p/DEBIAN/control" <<CTL
Package: verse
Version: $version
Architecture: $arch
Maintainer: MAN Developers <dev@man.local>
Installed-Size: $size
Depends: libwebkit2gtk-4.1-0, libgtk-3-0t64 | libgtk-3-0, gstreamer1.0-plugins-base, gstreamer1.0-plugins-good, gstreamer1.0-plugins-bad
Recommends: gstreamer1.0-libav
Section: sound
Priority: optional
Homepage: https://github.com/MANCorporation/Verse
Description: Verse: music with word-by-word lyrics
 Plays YouTube Music and the songs on this computer, with lyrics that light up
 word by word. Shows what plays in the MAN Bar.
CTL
dpkg-deb --root-owner-group -Zxz --build "$p" "$out" >/dev/null
echo "built $out ($version)"
