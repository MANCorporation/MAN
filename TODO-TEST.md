# MAN 10: what is left

## TEST 4 (published)
Cloud Drives added 2026-11-07 (man-installer 3.15.0 with rclone, Settings man9, desktop 1.4);
ISOs and `.upd` rebuilt with it:
- Settings → Cloud Drives below Online Accounts: all rclone providers, popular ones first.
  Tested in a VM with a WebDAV server: connect, files in Files, read/write/upload, still mounted
  after a reboot, server changes seen within a minute, one sidebar entry, 71 languages.
- Google Drive and Dropbox: the browser opens the provider's own login page. Cancel and closing
  Settings mid-login leave nothing behind (no crash, no rclone left waiting, no half drive).
- New x86 ISO: blank-disk install and first-run setup OK, Cloud Drives page present.
- ARM ISO: rclone, service and page are in it; not booted again (emulation is slow).
- `.upd` re-signed (1.82 GB), verified in MAN. The update flow itself is unchanged and was tested
  earlier today with the previous TEST 4 `.upd`.
- Dock 1.4: it stayed over a window that opened under the pointer; now it steps aside.
Not tested: a real login with an account (no test accounts here). Google's login uses rclone's
shared app key, which Google may retire during 2026; MAN may need its own Google key then.
rclone's own extra questions (rare, provider-specific) are in English.

Earlier on 2026-11-07 (man-installer 3.14.1, desktop 1.3, Settings man8):
- x86 ISO: install to a blank disk, first-run setup (encryption offered), reboot, login,
  /boot and /boot/efi mounted, version 10 TEST 4.
- Update: the published TEST 3 ISO installed, then `lfs/updates/MAN-10-TEST-4.upd` (1.80 GB,
  base 10.10, signed, verified in MAN) applied with MAN Update from a USB stick. Result:
  TEST 4, files kept, fstab repaired, "Your System Was Updated" notice.
- Dock: right-click menu OK; two monitors OK.
- GPL sources: `src/man-desktop/upstream/*.tar.gz` in git.

- ARM ISO (final build): install, first-run setup (encryption offered), /boot and /boot/efi
  mounted, live session starts on the desktop, one click on Install.

Fixed today:
- 3.14.1: /boot and /boot/efi had only 10 s to appear (slow disks: unmounted, encryption hidden).
  New installs drop it; an update repairs the kept fstab.
- Desktop 1.3: the live session opened in the Activities view, so "Install MAN…" needed two clicks.
- ISO boot menu: with the install USB left in, a staged update was skipped (the menu did not read
  the installed grubenv). Fixed and tested on x86. TEST 3's own ISO still has it: a TEST 3 user who
  left the stick in must remove it for the update to apply (it applies on the next start without it).

Published 2026-11-07: pre-release v10-test4 (x86 + ARM ISOs, `.upd`, DUHACH! 1.1.0 x64, all with
.sha256). GitHub turns "!" in file names into ".", so DUHACH! is uploaded as `DUHACH-<ver>-…zip`.
DUHACH! for Windows ARM64 is not uploaded: never run on real Windows ARM.

ARM in the emulator: GNOME needs >2 min to start, so GDM gives up the automatic login
("Session never registered") and shows the login screen; one click logs in. Real ARM is fast.

## TEST 10 (PC image built 2026-11-28)
PC image `lfs/.vmtest/test4.img` = "10 TEST 10" (base 10.10; backup test4-before-test10.img):
man-installer / man-system-tools / marquee 3.20.0 (Chronos backups, MAN Disks, profile pictures,
automatic printer drivers), Settings 1:51.0-1man11, man-desktop-shell 1.6, and the printing pieces
(cups-pk-helper, avahi-daemon, libnss-mdns, ipp-usb, python3-cups, system-config-printer-common).
Checked: dpkg clean, e2fsck clean, live session starts, no failed units.
Built: release/MAN-10-TEST-10-amd64.iso (UEFI boot to the welcome window checked), lfs/updates/MAN-10-TEST-10.upd
(1.86 GB, base 10.10, signature verified in MAN).
ARM + Apple images (2026-11-29): same 3.20.0 packages (arm64), Settings 1:51.1-1+b1man11 (built in
the ARM builder), desktop 1.6, printing pieces (avahi libraries moved 0.8-18 -> sid 0.8-20 for
avahi-daemon). ISOs release/MAN-10-TEST-10-{arm64,apple}.iso. ARM image booted in emulation:
login screen with initials, live session, Settings Users with the new picture.
Fixed the same day (Settings man12 on all three, man-system-tools rebuilt): initials are on MAN's
colours everywhere in Settings → Users (was green there, purple on the login screen); the printer
stack can move libraries up when nothing else fits (tested on the ARM TEST 9 system). All 3 ISOs and
the .upd rebuilt after the fix; .upd verified in MAN.
NOT done yet: website, publishing.
Real printer and camera hardware untested.

## TEST 9 (built 2026-11-21/22)
man-installer 3.18.0 + man-grub man6 in PC, ARM, Apple images ("10 TEST 9", base 10.10; PC backup
test4-before-test9.img); Apple image also got dev-tools/apple/root (DUHACH! top-bar menu, More Options,
man-apple-delete-macos). DUHACH! for Mac 1.1.0 .pkg (menu bar). MAN side tested in VMs (verbose start,
restore requested from "macOS", Delete macOS on a fake disk plain + LUKS). NOT tested on a real Mac:
the .pkg, the menu bar app, Boot into MAN, Delete MAN, Delete macOS, the top-bar menu on the Mac.
TEST 9 ISOs not boot-tested (same build steps as TEST 8). .upd verified in MAN.

## TEST 8 (built 2026-11-21)
Fix release, man-installer/man-system-tools/marquee 3.17.1 in PC, ARM and Apple images (stamped "10 TEST 8",
base 10.10; PC backup lfs/.vmtest/test4-before-test8.img). Fixes: installer copies again when files vanish
(empty Software after TEST 7 installs), man-flatpak-catalog-repair service for installed TEST 7 systems
(tested from the broken state: catalog back, Spotify found), App Installer apt status on fd 3 (Chrome
installs), Windows program window no longer hangs on the malware check. PC ISO install with internet
tested (catalog intact). MAN-10-TEST-8.upd verified in MAN. ARM/Mac ISOs not booted.

## TEST 7 (published 2026-11-20: pre-release v10-test7, all files)
PC image lfs/.vmtest/test4.img stamped "10 TEST 7" (base 10.10); backup of TEST 6:
lfs/.vmtest/test4-before-test7.img. New in it: man-installer / man-system-tools / marquee 3.17.0
(MAN Recovery, new logo everywhere, MAN error sound theme), man-desktop-shell 1.5 (MAN Login),
Settings man10 (login background), man-grub 2.14-3+man5 (boot picker on Alt, start-up screen,
quiet GRUB) with plymouth + plymouth-label 26.134.222-1 from Debian.
ISO release/MAN-10-TEST-7-amd64.iso (2.0 GB). Tested in a UEFI VM: live session, Erase install,
restart with the stick still in (picker 5 s -> installed MAN -> logo + bar -> MAN Setup).
Fixed after that test: a frame flashed after the picker (man5: invisible terminal box).
Known: ~2 s blue screen before MAN Setup appears; live session shows shutdown text ~2 s.
2026-11-20: ARM + Apple images TEST 7 (same packages, Settings man10 arm64); ISOs amd64/arm64/apple;
MAN-10-TEST-7.upd (base 10.10, verified in MAN); DUHACH! 1.1.1 / 1.0.1 (new logo); Asahi installer man4.
Live USB now shows the start-up screen too (plymouth.ignore-serial-consoles, selinux=0 in iso/grub.cfg).
ARM ISO only booted in emulation; Mac ISO not booted (no Mac here). Next: the video (user sends songs).

## TEST 6
Apple Silicon Macs (M1, M2, M3), tested by the owner on a MacBook Pro 14" M1 Pro: MAN Live USB
(boot loader set up from macOS with DUHACH! for Mac or MAN-Mac/install-man.sh: choice 1 boot
loader only, 2 boot loader + space, 3 space only), live system with Wi-Fi, sound, keyboard,
trackpad, screen, battery; install onto an external SSD; Startup Disk + "Restart to macOS"
(power menu); DUHACH! for Mac (AppleScript guide worked on the Mac; the new Adwaita-look
window, main.js, not yet run on a Mac). Images stamped "10 TEST 6" (base 10.10), man-installer
3.16.2 in all (PC: GRUB 43_man_windows fix). PC: Erase install with 3.16.2 + first start into
MAN Setup tested in a UEFI VM; PC ISO boots to the live welcome. Not tested: "Install on This
Mac" on the real Mac, the GRUB "macOS" entry (Show a start menu), m1n1 with the MAN logo
(m1n1 is not built here: its maintainers forbid AI tools; logo PNGs in dev-tools/apple/logo).
Mac online install (curl man-mac.sh, full package) is not published: untested.

## TEST 5
Published 2026-11-09: pre-release v10-test5 (x86 + ARM ISOs, `.upd` 1.79 GB signed and verified in
MAN, DUHACH! 1.1.0 x64). Mac sound (CS8409 driver) and MAN-only wallpapers. x86 ISO install +
first-run setup tested (setup shows only the 5 MAN wallpapers). Owner chose: publish before the
iMac test, keep the Hintersee photo (licence still unknown). Waiting: owner's iMac sound test.

Done for TEST 5 (in both images, not in an ISO yet):
- Wallpapers: man-live-config 1.0.6 ships MAN's own set only (MAN + Hintersee, Golden Gate Bridge,
  Western Alps, Yosemite) and removes gnome-backgrounds. A wallpaper whose file is gone is reset to the
  MAN one at login (/usr/libexec/man-wallpaper-check). Tested in an x86 VM.
  Before publishing: confirm the source and licence of hintersee.jpg (unknown; the others are public
  domain or CC0, credited in THIRD-PARTY-NOTICES.md).

1. Security updates: MAN blocks Debian from updating installed packages, so browser, FFmpeg and ClamAV
   only get fixes through a new `.upd`. Needs automatic updates.
2. `yt-dlp` needs its own way to update, or YouTube in Marquee stops working.
3. Marquee sharing: only on trusted networks, ask on new ones (it now starts at every login on any network).
4. Marquee player: subtitles first, then audio track choice, then game controller or remote.

## Smaller
- Marquee's own screens are English only.
- ARM: Windows programs only run if they are ARM64.
- The Dock has no Left/Right position, Trash or Drives (add if wanted).

## Other open items
- The owner's Marquee repo still has the `marquee-share` web page hole; the fix is `src/marquee/share-on-man.patch`.
- MAN Dock is All Rights Reserved (owner's decision) though it builds on GNOME Shell's GPL code.
- Not tested: real hardware, real graphics card, sound in Marquee, real ARM.
- Disk: root-owned leftovers in `~/Documents/MAN3` and `MAN/work` can only go with sudo.
  `~/Documents/MAN` has no git commits, so its scripts and sources are not backed up.

## TEST 11 (2026-11-30)

Built: all three images stamped "10 TEST 11" (base 10.10) with Settings man13,
man-system-tools 3.21.0 and Chess (+ GNOME 50 runtime). ISOs release/MAN-10-TEST-11-*,
signed update lfs/updates/MAN-10-TEST-11.upd (verified in MAN; no /var/lib/flatpak in it).
Tested on PC in QEMU: Chess, uninstalling Chess (Flatpak) and Calculator (.deb), protected
core apps, App Runtimes page, runtime update check. User tried it too ("works").
Not tried: the new Settings pages on ARM/Apple on screen; uninstalling an AppImage; the
update from TEST 10 to TEST 11 (Chess arriving through man-preinstalled-flatpaks).

## TEST 12 (2026-12-10)

Built: all three images stamped "10 TEST 12" (base 10.10; ARM/Apple with
dev-tools/arm64/t16-stamp.sh) with man-desktop-shell 1.11 (MAN Bar pills and small
player, MAN Cursors), Settings man22, GNOME Clocks 51.0-1man1, Verse 0.2.0 with the
libav GStreamer plugin, console-setup (keyboard at disk unlock, #2) and on Apple
alsa-ucm-conf-asahi (speakers, #1). ISOs release/MAN-10-TEST-12-*, signed update
lfs/updates/MAN-10-TEST-12.upd. Apple ISO is 2.136 GB: 11 MB under GitHub's 2 GiB limit.
Tested on PC in QEMU: pills, small player, Verse with the bar, media keys, date menu,
Settings switches; PC ISO boots to the live session.
Not tried: ARM/Apple on screen after these changes; local M4A playback in Verse;
real Mac speakers; the update from TEST 11 to TEST 12.
