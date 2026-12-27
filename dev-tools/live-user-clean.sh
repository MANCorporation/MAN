#!/bin/bash
# live-user-clean.sh IMAGE.img...: takes what building MAN left behind out of the live user's saved
# settings (keyboard layout, weather place, window sizes). ext4 images that no program uses; no root.
set -euo pipefail; PATH=$PATH:/sbin:/usr/sbin
f=/home/MANInstaller/.config/dconf/user
for i; do
    t=$(mktemp -d); mkdir $t/dconf; printf 'user-db:user\n' > $t/profile
    debugfs -R "dump $f $t/dconf/user" "$i" 2>/dev/null; [ -s $t/dconf/user ] || { echo "$i: no settings"; continue; }
    d() { XDG_CONFIG_HOME=$t DCONF_PROFILE=$t/profile dbus-run-session -- bash -c "$1" 2>/dev/null; }
    d 'for k in /org/gnome/desktop/input-sources/ /org/gnome/Weather/ /org/gnome/shell/weather/ /org/gnome/control-center/ /org/gnome/Console/ /org/gnome/calculator/ /org/gnome/calendar/ /org/gnome/baobab/ /org/gnome/epiphany/state/ /org/gnome/desktop/peripherals/keyboard/; do dconf reset -f $k; done; sleep 1'
    if d 'dconf dump /' | grep -qE "^sources=|New York"; then echo "$i: settings could not be cleaned" >&2; exit 1; fi
    d 'dconf dump /' | grep -q welcome-dialog || { echo "$i: other settings were lost" >&2; exit 1; }
    debugfs -w -f - "$i" >/dev/null 2>&1 <<C
rm $f
write $t/dconf/user $f
sif $f uid 1001
sif $f gid 1001
sif $f mode 0100600
C
    debugfs -R "dump $f $t/back" "$i" 2>/dev/null; cmp $t/back $t/dconf/user
    e2fsck -fn "$i" >/dev/null 2>&1 && echo "$i: clean, disk check ok"
    debugfs -R "stat $f" "$i" 2>/dev/null | grep -E "User|Mode"
    rm -rf $t
done
