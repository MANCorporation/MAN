#!/bin/bash
# build-deb.sh: debs/man-widgets_VERSION_all.deb (the widget host, gallery, man-widget and MAN's own
# widgets). The sidebar itself is the desktop part man-desktop/man-widgets in man-desktop-shell.
set -e
cd "$(dirname "$0")"; V=${1:-1.3}; R=$(mktemp -d); trap 'rm -rf "$R"' EXIT
install -d $R/DEBIAN $R/usr/{bin,libexec/man,share/{applications,mime/packages,man-widgets/{host,widgets,locales},icons/hicolor/scalable/apps,doc/man-widgets}}
install -m755 host/man-widget host/man-widget-gallery $R/usr/bin/
install -m755 host/man-widgets-host $R/usr/libexec/man/
install -m644 host/api.js host/theme.css $R/usr/share/man-widgets/host/
cp -r widgets/* $R/usr/share/man-widgets/widgets/
cp locales/*.json $R/usr/share/man-widgets/locales/ 2>/dev/null || echo "no translations yet"
install -m644 data/com.man.WidgetGallery.desktop data/com.man.Widgets.desktop $R/usr/share/applications/
install -m644 data/man-widgets.xml $R/usr/share/mime/packages/
install -m644 data/com.man.WidgetGallery.svg $R/usr/share/icons/hicolor/scalable/apps/
install -m644 WIDGETS.md $R/usr/share/doc/man-widgets/
python3 desktop-names.py $R/usr/share/applications/com.man.WidgetGallery.desktop
chmod -R u=rwX,go=rX $R/usr
cat > $R/DEBIAN/control <<C
Package: man-widgets
Version: $V
Architecture: all
Maintainer: MAN Developers <dev@man.local>
Section: gnome
Priority: optional
Depends: gjs, gir1.2-webkit2-4.1, gir1.2-gtk-3.0, gir1.2-gtk-4.0, gir1.2-adw-1, gir1.2-soup-3.0, bubblewrap, xdg-dbus-proxy, python3:any
Description: MAN's widgets: clock, weather, calendar, music and more, for the sidebar and the desktop
 Runs small web pages in a sandbox as desktop widgets, with a gallery to add more
 and a tool to make them.
C
mkdir -p debs; dpkg-deb --root-owner-group -Zxz -b $R debs/man-widgets_${V}_all.deb
