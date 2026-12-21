#!/bin/bash
# Build man-system-tools and man-installer .deb packages.
#   packaging/build-debs.sh [output-dir]
#   DEB_ARCH=arm64 packaging/build-debs.sh   # ARM64: cross-compiled (Rust target
#       aarch64-unknown-linux-gnu; set the linker and an arm64 sysroot, see
#       dev-tools/arm64/cross-env.sh)
# Needs a Rust toolchain and pkg-config files for GTK 4 >= 4.16 and
# libadwaita >= 1.6 (set PKG_CONFIG_PATH / PKG_CONFIG_SYSROOT_DIR if they are
# not installed system-wide).
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
out=${1:-$here/target/debs}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/Cargo.toml" | head -n1)
data=$here/data

arch=${DEB_ARCH:-amd64}
case $arch in
    amd64) grub_efi=grub-efi-amd64-bin
           cargo build --release --manifest-path "$here/Cargo.toml" --workspace
           bin=$here/target/release ;;
    arm64) grub_efi=grub-efi-arm64-bin
           cargo build --release --manifest-path "$here/Cargo.toml" --workspace --target aarch64-unknown-linux-gnu
           bin=$here/target/aarch64-unknown-linux-gnu/release ;;
    *) echo "DEB_ARCH must be amd64 or arm64" >&2; exit 2 ;;
esac
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$out"

put() { # put SRC DEST MODE
    install -D -m "$3" "$1" "$2"
}
# /usr/share/doc/<package>/copyright: MAN's license + the Rust libraries in it.
copyright() { # copyright PKGROOT
    local d="$1/usr/share/doc/$(basename "$1")"
    mkdir -p "$d"
    { cat "$here/../LICENSE"; echo; echo; cat "$here/THIRD-PARTY-RUST.txt"; } > "$d/copyright"
    chmod 0644 "$d/copyright"
}

# ── man-system-tools ────────────────────────────────────────────────
r=$stage/man-system-tools
put "$bin/man-installer-backend" "$r/usr/libexec/man-installer/man-installer-backend" 0755
put "$bin/man-snapshots" "$r/usr/bin/man-snapshots" 0755
# Chronos (backups) and MAN Disks; GNOME Disks stays for other apps but leaves the app grid.
put "$bin/man-chronos" "$r/usr/bin/man-chronos" 0755
put "$bin/man-disks" "$r/usr/bin/man-disks" 0755
put "$data/applications/com.man.Chronos.desktop" "$r/usr/share/applications/com.man.Chronos.desktop" 0644
put "$data/applications/com.man.Disks.desktop" "$r/usr/share/applications/com.man.Disks.desktop" 0644
put "$data/chronos/org.gnome.DiskUtility.desktop" "$r/usr/local/share/applications/org.gnome.DiskUtility.desktop" 0644
for i in com.man.Chronos com.man.ChronosDrive; do
    put "$data/icons/$i.svg" "$r/usr/share/icons/hicolor/scalable/apps/$i.svg" 0644
    put "$data/icons/$i-symbolic.svg" "$r/usr/share/icons/hicolor/symbolic/apps/$i-symbolic.svg" 0644
done
put "$data/chronos/71-man-chronos.rules" "$r/usr/lib/udev/rules.d/71-man-chronos.rules" 0644
put "$data/chronos/49-man-chronos.rules" "$r/usr/share/polkit-1/rules.d/49-man-chronos.rules" 0644
put "$data/applications/com.man.Snapshots.desktop" "$r/usr/share/applications/com.man.Snapshots.desktop" 0644
put "$bin/man-oobe" "$r/usr/bin/man-oobe" 0755
put "$bin/man-update" "$r/usr/bin/man-update" 0755
put "$bin/man-update-check" "$r/usr/bin/man-update-check" 0755
put "$data/updates/man-update-check.service" "$r/usr/lib/systemd/user/man-update-check.service" 0644
put "$data/updates/man-update-check.timer" "$r/usr/lib/systemd/user/man-update-check.timer" 0644
put "$data/cloud/man-cloud@.service" "$r/usr/lib/systemd/user/man-cloud@.service" 0644
put "$data/updates/com.man.UpdateCheck.service" "$r/usr/share/dbus-1/services/com.man.UpdateCheck.service" 0644
put "$data/updates/com.man.UpdateCheck.desktop" "$r/usr/share/applications/com.man.UpdateCheck.desktop" 0644
put "$data/schemas/com.man.Updates.gschema.xml" "$r/usr/share/glib-2.0/schemas/com.man.Updates.gschema.xml" 0644
put "$data/flatpak/man-flatpak-sandbox" "$r/usr/libexec/man/man-flatpak-sandbox" 0755
put "$data/flatpak/man-flatpak-catalog-repair" "$r/usr/libexec/man/man-flatpak-catalog-repair" 0755
put "$data/polkit/com.man.flatpak.policy" "$r/usr/share/polkit-1/actions/com.man.flatpak.policy" 0644
# Settings → Apps (Uninstall) and Settings → App Runtimes.
put "$data/apps/man-apps" "$r/usr/libexec/man/man-apps" 0755
# Flatpak apps that come with MAN (Chess), for this CPU, installed once by
# man-preinstalled-flatpaks.service (image builds run it with network).
put "$data/flatpak/man-preinstalled-flatpaks" "$r/usr/libexec/man/man-preinstalled-flatpaks" 0755
# Less memory: GNOME Software no longer runs in the background (Flatpak apps are
# updated by man-flatpak-update.timer), calendar reminders only with something to
# remind about. The autostart entries are diverted in postinst.
put "$data/trim/man-calendar-reminders" "$r/usr/libexec/man/man-calendar-reminders" 0755
put "$data/trim/man-flatpak-update.service" "$r/usr/lib/systemd/system/man-flatpak-update.service" 0644
put "$data/trim/man-flatpak-update.timer" "$r/usr/lib/systemd/system/man-flatpak-update.timer" 0644
put "$data/flatpak/man-preinstalled-flatpaks.service" "$r/usr/lib/systemd/system/man-preinstalled-flatpaks.service" 0644
case $arch in amd64) fp_arch=x86_64 ;; arm64) fp_arch=aarch64 ;; esac
for f in "$data/flatpak/preinstalled/$fp_arch"/*.flatpak; do
    put "$f" "$r/usr/share/man/flatpak-apps/$(basename "$f")" 0644
done
put "$bin/man-mkupd" "$r/usr/bin/man-mkupd" 0755
put "$data/version/man-set-version" "$r/usr/bin/man-set-version" 0755
put "$bin/man-app-installer" "$r/usr/bin/man-app-installer" 0755
put "$bin/man-windows-program" "$r/usr/bin/man-windows-program" 0755
put "$bin/man-download-scan" "$r/usr/bin/man-download-scan" 0755
put "$data/windows/man-download-scan.service" "$r/usr/lib/systemd/user/man-download-scan.service" 0644
put "$data/windows/clamav/man-rules.ldb" "$r/usr/share/man/clamav/man-rules.ldb" 0644
put "$data/windows/clamav/man-known.hsb" "$r/usr/share/man/clamav/man-known.hsb" 0644
put "$data/applications/com.man.DownloadScan.desktop" "$r/usr/share/applications/com.man.DownloadScan.desktop" 0644
put "$data/icons/man-alert-warning.svg" "$r/usr/share/icons/hicolor/scalable/apps/man-alert-warning.svg" 0644
put "$data/icons/man-alert-danger.svg" "$r/usr/share/icons/hicolor/scalable/apps/man-alert-danger.svg" 0644
put "$data/gtk/man-alerts.css" "$r/etc/skel/.config/gtk-4.0/gtk.css" 0644
put "$data/windows/man-windows-bypass" "$r/usr/libexec/man-installer/man-windows-bypass" 0755
put "$data/windows/90-man-freshclam" "$r/etc/NetworkManager/dispatcher.d/90-man-freshclam" 0755
put "$data/polkit/com.man.windows.policy" "$r/usr/share/polkit-1/actions/com.man.windows.policy" 0644
put "$data/applications/com.man.WindowsProgram.desktop" "$r/usr/share/applications/com.man.WindowsProgram.desktop" 0644
put "$data/icons/com.man.WindowsProgram.svg" "$r/usr/share/icons/hicolor/scalable/apps/com.man.WindowsProgram.svg" 0644
put "$bin/man-app-installer-helper" "$r/usr/libexec/man-installer/man-app-installer-helper" 0755
put "$data/applications/com.man.AppInstaller.desktop" "$r/usr/share/applications/com.man.AppInstaller.desktop" 0644
put "$data/applications/gnome-mimeapps.list" "$r/etc/xdg/gnome-mimeapps.list" 0644
put "$data/icons/com.man.AppInstaller.svg" "$r/usr/share/icons/hicolor/scalable/apps/com.man.AppInstaller.svg" 0644
put "$data/flatpak/man-flatpak.tmpfiles" "$r/usr/lib/tmpfiles.d/man-flatpak.conf" 0644
put "$data/flatpak/man-flatpak-user.tmpfiles" "$r/usr/share/user-tmpfiles.d/man-flatpak.conf" 0644
put "$data/polkit/com.man.apps.policy" "$r/usr/share/polkit-1/actions/com.man.apps.policy" 0644
put "$data/applications/com.man.Updater.desktop" "$r/usr/share/applications/com.man.Updater.desktop" 0644
put "$data/autostart/com.man.UpdateNotice.desktop" "$r/etc/xdg/autostart/com.man.UpdateNotice.desktop" 0644
put "$data/icons/com.man.Updater.svg" "$r/usr/share/icons/hicolor/scalable/apps/com.man.Updater.svg" 0644
put "$data/icons/com.man.Updates-symbolic.svg" "$r/usr/share/icons/hicolor/symbolic/apps/com.man.Updates-symbolic.svg" 0644
put "$data/mime/man-update.xml" "$r/usr/share/mime/packages/man-update.xml" 0644
put "$data/keys/man.pub" "$r/usr/share/man/update-keys/man.pub" 0644
put "$data/grub/41_man_update" "$r/etc/grub.d/41_man_update" 0755
put "$data/initramfs/man-update.premount" "$r/usr/share/initramfs-tools/scripts/local-premount/man-update" 0755
put "$data/oobe/man-oobe-session" "$r/usr/libexec/man-oobe/man-oobe-session" 0755
put "$data/oobe/man-oobe.desktop" "$r/usr/share/wayland-sessions/man-oobe.desktop" 0644
put "$data/oobe/com.man.Oobe.desktop" "$r/usr/share/applications/com.man.Oobe.desktop" 0644
put "$data/icons/com.man.Oobe.svg" "$r/usr/share/icons/hicolor/scalable/apps/com.man.Oobe.svg" 0644
put "$data/icons/com.man.Globe.svg" "$r/usr/share/icons/hicolor/scalable/apps/com.man.Globe.svg" 0644
put "$data/oobe/49-man-oobe.rules" "$r/usr/share/polkit-1/rules.d/49-man-oobe.rules" 0644
put "$data/initramfs/man-encrypt.hook" "$r/usr/share/initramfs-tools/hooks/man-encrypt" 0755
put "$data/initramfs/man-encrypt.premount" "$r/usr/share/initramfs-tools/scripts/init-premount/man-encrypt" 0755
put "$data/metainfo/com.man.Snapshots.metainfo.xml" "$r/usr/share/metainfo/com.man.Snapshots.metainfo.xml" 0644
put "$data/icons/com.man.Snapshots.svg" "$r/usr/share/icons/hicolor/scalable/apps/com.man.Snapshots.svg" 0644
put "$data/polkit/com.man.system.policy" "$r/usr/share/polkit-1/actions/com.man.system.policy" 0644
put "$data/grub/42_man_snapshots" "$r/etc/grub.d/42_man_snapshots" 0755
put "$data/grub/43_man_windows" "$r/etc/grub.d/43_man_windows" 0755
put "$data/duhach/man-duhach-cleanup" "$r/usr/libexec/man/man-duhach-cleanup" 0755
put "$data/initramfs/man-rollback.hook" "$r/usr/share/initramfs-tools/hooks/man-rollback" 0755
put "$data/initramfs/man-rollback.premount" "$r/usr/share/initramfs-tools/scripts/local-premount/man-rollback" 0755
put "$data/grub/45_man_recovery" "$r/etc/grub.d/45_man_recovery" 0755
# The boot menu (picker shown while Alt is held); its GRUB and theme: man-grub.
put "$data/grub/06_man_bootmenu" "$r/etc/grub.d/06_man_bootmenu" 0755
put "$data/grub/49_man_bootmenu" "$r/etc/grub.d/49_man_bootmenu" 0755
put "$data/grub/bootmenu-lib.sh" "$r/usr/lib/man/grub/bootmenu-lib.sh" 0644
put "$data/initramfs/man-recovery.hook" "$r/usr/share/initramfs-tools/hooks/man-recovery" 0755
put "$data/initramfs/man-recovery.bottom" "$r/usr/share/initramfs-tools/scripts/local-bottom/man-recovery" 0755
put "$data/initramfs/man-recovery.post-update" "$r/etc/initramfs/post-update.d/man-recovery" 0755
for u in man-chronos-backup.service man-chronos-auto.service man-chronos.timer man-kept-debs.service man-flatpak-catalog-repair.service man-esp-requests.service man-snapshot-daily.service man-snapshot-daily.timer man-boot-cleanup.service man-boot-cleanup.timer man-oobe-cleanup.service man-encrypt.service man-update-finish.service man-duhach-cleanup.service; do
    put "$data/systemd/$u" "$r/usr/lib/systemd/system/$u" 0644
done
put "$data/apt/80man-snapshot" "$r/etc/apt/apt.conf.d/80man-snapshot" 0644
put "$data/apt/man-debian.sources" "$r/etc/apt/sources.list.d/man-debian.sources" 0644
put "$data/apt/man-debian.pref" "$r/etc/apt/preferences.d/man-debian" 0644
put "$data/config/snapshots.conf" "$r/etc/man/snapshots.conf" 0644
for l in man-logo man-logo-text man-logo-text-dark; do
    put "$data/logo/$l.svg" "$r/usr/share/icons/hicolor/scalable/apps/$l.svg" 0644
done
for l in man-logo-badge man-logo-gdm; do
    put "$data/logo/$l.svg" "$r/usr/share/icons/hicolor/scalable/apps/$l.svg" 0644
done
put "$data/gdm/95-man-logo" "$r/usr/share/gdm/dconf/95-man-logo" 0644
# MAN's sound theme: the error sound for errors and the alert bell (GNOME's
# "bell-window-system", terminals' bell); the rest from freedesktop.
put "$data/sounds/man/index.theme" "$r/usr/share/sounds/man/index.theme" 0644
put "$data/sounds/man/stereo/dialog-error.wav" "$r/usr/share/sounds/man/stereo/dialog-error.wav" 0644
for s in bell bell-window-system bell-terminal dialog-warning; do
    ln -s dialog-error.wav "$r/usr/share/sounds/man/stereo/$s.wav"
done
put "$data/gdm/man-gdm-logo.png" "$r/usr/share/pixmaps/man-gdm-logo.png" 0644
# Printers: driver downloads, automatic USB set-up, no locked Printers page for admins.
put "$data/printers/man-printer-driver" "$r/usr/libexec/man/man-printer-driver" 0755
put "$data/printers/debian-trixie.sources" "$r/usr/share/man/printers/debian-trixie.sources" 0644
put "$data/printers/drivers.json.gz" "$r/usr/share/man/printers/drivers.json.gz" 0644
put "$data/printers/com.man.printers.policy" "$r/usr/share/polkit-1/actions/com.man.printers.policy" 0644
put "$data/printers/49-man-printers.rules" "$r/usr/share/polkit-1/rules.d/49-man-printers.rules" 0644
put "$data/printers/71-man-printers.rules" "$r/usr/lib/udev/rules.d/71-man-printers.rules" 0644
put "$data/printers/man-printer-setup.service" "$r/usr/lib/systemd/system/man-printer-setup.service" 0644
put "$data/printers/man-printer-stack.service" "$r/usr/lib/systemd/system/man-printer-stack.service" 0644
case $arch in amd64) multiarch=x86_64-linux-gnu ;; arm64) multiarch=aarch64-linux-gnu ;; esac
sed -i "s|@MULTIARCH@|$multiarch|" "$r/usr/lib/systemd/system/man-printer-stack.service"
# MAN's own profile pictures (Settings > Users > Profile Picture, MAN Setup).
for f in "$data"/faces/*.png; do
    put "$f" "$r/usr/share/pixmaps/faces/$(basename "$f")" 0644
done
put "$data/schemas/20_man-desktop.gschema.override" "$r/usr/share/glib-2.0/schemas/20_man-desktop.gschema.override" 0644
copyright "$r"
mkdir -p "$r/DEBIAN"
# The printing pieces are only recommended: they are in the MAN image, and
# this package installed alone (not with a whole image) must never be left
# half installed. man-printer-stack.service then installs what is missing.
cat > "$r/DEBIAN/control" <<EOF
Package: man-system-tools
Version: $version
Architecture: $arch
Maintainer: MAN Developers <dev@man.local>
Section: admin
Priority: optional
Depends: libc6 (>= 2.34), libgtk-4-1 (>= 4.16), libadwaita-1-0 (>= 1.6), btrfs-progs, rsync, gdisk, parted, dosfstools, e2fsprogs, cryptsetup, cryptsetup-initramfs, initramfs-tools, busybox, $grub_efi, grub2-common, man-grub, pkexec, polkitd, util-linux, mutter, libglib2.0-bin, network-manager, dbus-daemon, dconf-cli, zstd, tar, efibootmgr, locales, iso-codes, tzdata, curl, apt, flatpak, libfuse2t64, rclone, fuse3, wine, clamav, clamav-freshclam, zenity, exfatprogs, ntfs-3g, udisks2, cups
Recommends: cups-pk-helper, avahi-daemon, libnss-mdns, ipp-usb, system-config-printer-common, python3-cups
Description: MAN system backend, MAN Setup and snapshot manager
 Privileged backend used by the MAN installer, the Snapshots app for
 creating and restoring Btrfs system snapshots, MAN Setup (first-start
 setup with optional disk encryption), daily and pre-update
 automatic snapshots, boot-menu snapshot restore, MAN Update, App
 Installer (.deb, Flatpak and AppImage files), the malware check and
 warnings for Windows programs, Chronos backups, MAN Disks and printer
 driver downloads.
EOF
printf '%s\n' /etc/grub.d/06_man_bootmenu /etc/grub.d/41_man_update /etc/grub.d/42_man_snapshots /etc/grub.d/43_man_windows /etc/grub.d/49_man_bootmenu /etc/apt/apt.conf.d/80man-snapshot /etc/man/snapshots.conf /etc/xdg/gnome-mimeapps.list /etc/apt/sources.list.d/man-debian.sources /etc/apt/preferences.d/man-debian > "$r/DEBIAN/conffiles"
cat > "$r/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if [ "$1" = configure ]; then
    systemctl disable man-boot-cleanup.service >/dev/null 2>&1 || true
    systemctl --global enable man-update-check.timer >/dev/null 2>&1 || true
    systemctl --global enable man-download-scan.service >/dev/null 2>&1 || true
    # Per-user tmpfiles (Flatpak export folders exist before GNOME starts).
    systemctl --global enable systemd-tmpfiles-setup.service >/dev/null 2>&1 || true
    systemctl enable man-snapshot-daily.timer man-boot-cleanup.timer man-oobe-cleanup.service man-encrypt.service man-update-finish.service man-duhach-cleanup.service man-kept-debs.service man-flatpak-catalog-repair.service man-esp-requests.service man-printer-stack.service man-preinstalled-flatpaks.service man-flatpak-update.timer >/dev/null 2>&1 || true
    # The malware database for Windows programs stays up to date by itself.
    systemctl enable clamav-freshclam.service >/dev/null 2>&1 || true
    if [ -d /run/systemd/system ]; then
        systemctl daemon-reload || true
        systemctl start man-snapshot-daily.timer man-boot-cleanup.timer || true
        udevadm control --reload >/dev/null 2>&1 || true
        # Chronos was set up before this update: keep its timer running.
        if [ -f /etc/man/chronos.json ] && grep -q '"uuid"' /etc/man/chronos.json; then
            systemctl enable --now man-chronos.timer >/dev/null 2>&1 || true
        fi
    fi
    # The image was built with a local package folder as apt source; it does
    # not exist on MAN systems (Debian comes from man-debian.sources).
    if [ -f /etc/apt/sources.list ]; then
        sed -i 's|^deb \[trusted=yes\] copy:///.*|# &|' /etc/apt/sources.list
    fi
    systemd-tmpfiles --create /usr/lib/tmpfiles.d/man-flatpak.conf >/dev/null 2>&1 || true
    update-mime-database /usr/share/mime 2>/dev/null || true
    update-desktop-database -q /usr/share/applications 2>/dev/null || true
    gtk-update-icon-cache -q -f /usr/share/icons/hicolor 2>/dev/null || true
    glib-compile-schemas /usr/share/glib-2.0/schemas 2>/dev/null || true
    # The MAN logo on the login screen (GDM's greeter dconf database).
    [ -x /usr/share/gdm/generate-config ] && /usr/share/gdm/generate-config >/dev/null 2>&1 || true
    # live-boot (needed by the live session package) puts the radeon/nouveau
    # drivers and ~500 firmware files into every initramfs; MAN's ISO has its
    # own start-up code, so its hooks are moved aside.
    mkdir -p /usr/lib/man/disabled-initramfs-hooks
    for h in kms live; do
        dpkg-divert --package man-system-tools --rename --quiet \
            --divert /usr/lib/man/disabled-initramfs-hooks/$h --add /usr/share/initramfs-tools/hooks/$h
    done
    # Less memory at login: GNOME Software stays closed until opened, calendar
    # reminders start only when there is something to remind about. Debian's
    # entries are moved aside (dpkg-divert) and MAN's versions written in place.
    A=/etc/xdg/autostart
    D=/usr/lib/man/diverted-autostart
    mkdir -p "$D"
    for e in org.gnome.Software org.gnome.Evolution-alarm-notify; do
        # (Outside the autostart folder: GNOME reads every file in there.)
        if ! dpkg-divert --list "$A/$e.desktop" | grep -q man-system-tools; then
            dpkg-divert --package man-system-tools --rename --quiet \
                --divert "$D/$e.desktop" --add "$A/$e.desktop"
        fi
        if [ -f "$D/$e.desktop" ]; then
            case $e in
                org.gnome.Software)
                    grep -v '^X-GNOME-Autostart-enabled=' "$D/$e.desktop" > "$A/$e.desktop"
                    printf 'X-GNOME-Autostart-enabled=false\nHidden=true\n' >> "$A/$e.desktop" ;;
                *)
                    sed 's|^Exec=.*evolution-alarm-notify|Exec=/usr/libexec/man/man-calendar-reminders|' \
                        "$D/$e.desktop" > "$A/$e.desktop" ;;
            esac
            chmod 0644 "$A/$e.desktop"
        fi
    done
    # GNOME's session also starts GNOME Software as a service: MAN's copy of that
    # list (in /etc, it takes the place of GNOME's) leaves it out. Opening Software
    # still starts it.
    T=gnome-session-services.target
    if [ -f "/usr/lib/systemd/user/$T" ]; then
        mkdir -p /etc/systemd/user
        { echo "# MAN: GNOME's $T without gnome-software.service (made by man-system-tools)"
          grep -v '^Wants=gnome-software.service' "/usr/lib/systemd/user/$T"; } > "/etc/systemd/user/$T"
        chmod 0644 "/etc/systemd/user/$T"
    fi
    # The MAN logo in Settings > About (and anything else reading os-release).
    if [ -f /usr/lib/os-release ] && ! grep -q "^LOGO=" /usr/lib/os-release; then
        echo "LOGO=man-logo" >> /usr/lib/os-release
    fi
    # Wallpaper thumbnails for MAN Setup, so its Customize page opens instantly.
    man-oobe --generate-thumbnails >/dev/null 2>&1 || true
    # On an installed MAN system, add the restore hook and boot entries now.
    if mountpoint -q /.snapshots 2>/dev/null && [ -f /boot/grub/grub.cfg ]; then
        update-initramfs -u -k all || true
        update-grub || true
    fi
fi
EOF
cat > "$r/DEBIAN/prerm" <<'EOF'
#!/bin/sh
set -e
if [ "$1" = remove ]; then
    systemctl disable --now man-snapshot-daily.timer man-boot-cleanup.timer man-chronos.timer >/dev/null 2>&1 || true
    systemctl --global disable man-update-check.timer man-download-scan.service >/dev/null 2>&1 || true
    for h in kms live; do
        dpkg-divert --package man-system-tools --rename --quiet --remove /usr/share/initramfs-tools/hooks/$h || true
    done
    for e in org.gnome.Software org.gnome.Evolution-alarm-notify; do
        rm -f "/etc/xdg/autostart/$e.desktop"
        dpkg-divert --package man-system-tools --rename --quiet \
            --divert "/usr/lib/man/diverted-autostart/$e.desktop" --remove "/etc/xdg/autostart/$e.desktop" || true
    done
    grep -q '^# MAN:' /etc/systemd/user/gnome-session-services.target 2>/dev/null && rm -f /etc/systemd/user/gnome-session-services.target
fi
EOF
chmod 0755 "$r/DEBIAN/postinst" "$r/DEBIAN/prerm"

# ── man-installer ───────────────────────────────────────────────────
r=$stage/man-installer
put "$bin/man-installer" "$r/usr/bin/man-installer" 0755
put "$data/applications/com.man.Installer.desktop" "$r/usr/share/applications/com.man.Installer.desktop" 0644
put "$data/autostart/com.man.Installer.desktop" "$r/etc/xdg/autostart/com.man.Installer.desktop" 0644
put "$data/metainfo/com.man.Installer.metainfo.xml" "$r/usr/share/metainfo/com.man.Installer.metainfo.xml" 0644
put "$data/icons/com.man.Installer.svg" "$r/usr/share/icons/hicolor/scalable/apps/com.man.Installer.svg" 0644
put "$data/polkit/49-man-live.rules" "$r/etc/polkit-1/rules.d/49-man-live.rules" 0644
# MAN Recovery: only inside the recovery system (@recovery), which is made
# from a system that still has this package.
put "$bin/man-recovery" "$r/usr/bin/man-recovery" 0755
put "$data/recovery/man-recovery-session" "$r/usr/libexec/man-recovery/man-recovery-session" 0755
put "$data/recovery/man-recovery.desktop" "$r/usr/share/wayland-sessions/man-recovery.desktop" 0644
put "$data/recovery/com.man.Recovery.desktop" "$r/usr/share/applications/com.man.Recovery.desktop" 0644
copyright "$r"
mkdir -p "$r/DEBIAN"
cat > "$r/DEBIAN/control" <<EOF
Package: man-installer
Version: $version
Architecture: $arch
Maintainer: MAN Developers <dev@man.local>
Section: admin
Priority: optional
Depends: man-system-tools (= $version), libgtk-4-1 (>= 4.16), libadwaita-1-0 (>= 1.6)
Recommends: gnome-disk-utility
Description: MAN graphical installer
 Installs MAN from the live session: whole-disk or custom partitioning,
 LUKS2 encryption, and reinstalling while keeping /home. The system uses
 Btrfs with @system, @home and @snapshots subvolumes sharing free space.
EOF
printf '%s\n' /etc/xdg/autostart/com.man.Installer.desktop /etc/polkit-1/rules.d/49-man-live.rules > "$r/DEBIAN/conffiles"
cat > "$r/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if [ "$1" = configure ]; then
    gtk-update-icon-cache -q -f /usr/share/icons/hicolor 2>/dev/null || true
fi
EOF
chmod 0755 "$r/DEBIAN/postinst"

# ── marquee ─────────────────────────────────────────────────────────
# The media centre and its sharing service come from src/marquee/build.sh.
m=$here/../src/marquee/out/$arch
r=$stage/marquee
put "$bin/man-marquee" "$r/usr/bin/marquee" 0755
put "$m/marquee" "$r/usr/libexec/marquee/marquee" 0755
put "$m/marquee-share" "$r/usr/libexec/marquee/marquee-share" 0755
put "$data/marquee/marquee-share.service" "$r/usr/lib/systemd/user/marquee-share.service" 0644
put "$data/applications/com.man.Marquee.desktop" "$r/usr/share/applications/com.man.Marquee.desktop" 0644
put "$m/appicon/marquee.svg" "$r/usr/share/icons/hicolor/scalable/apps/marquee.svg" 0644
d=$r/usr/share/doc/marquee
mkdir -p "$d"
{ cat "$m/LICENSE"; echo; echo; cat "$m/THIRD_PARTY_NOTICES.md"; } > "$d/copyright"
chmod 0644 "$d/copyright"
mkdir -p "$r/DEBIAN"
cat > "$r/DEBIAN/control" <<EOF
Package: marquee
Version: $version
Architecture: $arch
Maintainer: MAN Developers <dev@man.local>
Section: video
Priority: optional
Depends: man-system-tools (= $version), libgtk-4-1 (>= 4.16), libadwaita-1-0 (>= 1.6), libasound2t64, libgl1, libx11-6, libxi6, ffmpeg
Recommends: yt-dlp
Description: Living-room media centre, and sharing of libraries on the network
 Plays movies, music and photos, and shares libraries with other computers
 on the same network.
EOF
cat > "$r/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if [ "$1" = configure ]; then
    update-desktop-database -q /usr/share/applications 2>/dev/null || true
    gtk-update-icon-cache -q -f /usr/share/icons/hicolor 2>/dev/null || true
fi
EOF
chmod 0755 "$r/DEBIAN/postinst"

# Translations: catalogs for both apps go into man-system-tools; the .desktop
# files of both packages get their Name[xx]/Comment[xx] lines.
python3 "$here/po/build-mo.py" "$stage/man-system-tools/usr/share/locale" $(find "$stage" -name '*.desktop')

for p in man-system-tools man-installer marquee; do
    dpkg-deb --root-owner-group -Zxz -b "$stage/$p" "$out/${p}_${version}_$arch.deb" >/dev/null
    echo "built $out/${p}_${version}_$arch.deb"
done
