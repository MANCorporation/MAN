#!/bin/bash
# build-deb.sh: debs/man-security-updates_VERSION_all.deb
set -e
cd "$(dirname "$0")"; V=${1:-1.0}; R=$(mktemp -d); trap 'rm -rf "$R"' EXIT; S=$R/usr/share/man-security-updates
install -Dm755 man-security-updates $R/usr/libexec/man/man-security-updates
install -Dm644 sources/debian.sources $S/sources/debian.sources; install -Dm644 preferences/debian.pref $S/preferences/debian.pref
install -Dm644 security-updates.conf $R/etc/man/security-updates.conf
install -Dm644 -t $R/usr/lib/systemd/system man-security-updates.service man-security-updates.timer
install -Dm644 com.man.security-updates.policy $R/usr/share/polkit-1/actions/com.man.security-updates.policy
mkdir -p $R/DEBIAN debs; chmod -R u=rwX,go=rX $R; echo /etc/man/security-updates.conf > $R/DEBIAN/conffiles
cat > $R/DEBIAN/control <<C
Package: man-security-updates
Version: $V
Architecture: all
Maintainer: MAN Developers <dev@man.local>
Section: admin
Priority: optional
Depends: debsecan, apt, python3:any, debian-archive-keyring, ca-certificates
Description: Security fixes for the programs that come with MAN, once a day
 Takes Debian's fixes under strict rules and leaves MAN's own parts alone.
C
cat > $R/DEBIAN/postinst <<'C'
#!/bin/sh
set -e
if [ "$1" = configure ]; then
    systemctl enable man-security-updates.timer >/dev/null 2>&1 || true
    if [ -d /run/systemd/system ]; then systemctl daemon-reload || true; systemctl start man-security-updates.timer || true; fi
fi
C
chmod 755 $R/DEBIAN/postinst; dpkg-deb --root-owner-group -Zxz -b $R debs/man-security-updates_${V}_all.deb
