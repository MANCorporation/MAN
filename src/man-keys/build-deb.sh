#!/bin/bash
# build-deb.sh VERSION: debs/man-keys_VERSION_all.deb (the daemon; keyd comes from Debian).
set -e
cd "$(dirname "$0")"; V=${1:-1.0}; R=$(mktemp -d)
install -Dm755 man-keysd $R/usr/libexec/man/man-keysd
install -Dm755 man-keys $R/usr/bin/man-keys
install -Dm644 man-keysd.service $R/usr/lib/systemd/system/man-keysd.service
install -Dm644 /dev/stdin $R/usr/share/doc/man-keys/copyright <<'C'
man-keys: MAN's shortcut keys. Copyright MAN Corporation, all rights reserved.
It configures keyd (Debian package keyd, MIT license, https://github.com/rvaiya/keyd).
C
mkdir -p $R/DEBIAN
cat > $R/DEBIAN/control <<C
Package: man-keys
Version: $V
Architecture: all
Maintainer: MAN Corporation <man@mancorporation.com>
Depends: keyd, python3
Section: utils
Priority: optional
Description: MAN shortcut keys
 Choose the shortcut key (Ctrl, Alt or Command) and the Super key; Mac style shortcuts.
C
cat > $R/DEBIAN/postinst <<'C'
#!/bin/sh
set -e
if [ -d /run/systemd/system ]; then
  systemctl daemon-reload >/dev/null 2>&1 || true
  systemctl enable man-keysd.service >/dev/null 2>&1 || true
  systemctl restart man-keysd.service >/dev/null 2>&1 || true
else
  mkdir -p /etc/systemd/system/multi-user.target.wants
  ln -sf /usr/lib/systemd/system/man-keysd.service /etc/systemd/system/multi-user.target.wants/man-keysd.service
fi
C
cat > $R/DEBIAN/prerm <<'C'
#!/bin/sh
set -e
if [ "$1" = remove ]; then
  systemctl disable --now man-keysd.service >/dev/null 2>&1 || true
  rm -f /etc/keyd/man.conf
fi
C
chmod 755 $R/DEBIAN/postinst $R/DEBIAN/prerm
mkdir -p debs; dpkg-deb --root-owner-group -Zxz --build $R debs/man-keys_${V}_all.deb >/dev/null; rm -rf $R
echo built debs/man-keys_${V}_all.deb
