#!/bin/bash
# Runs once as root (multi-user) in bar-base.qcow2, the base of the MAN Bar test VM:
# user alex (password manvideo1) logs in by himself, glass on, no welcome dialog.
set -x
S=/mnt/bar
dpkg -r man-installer 2>&1 | tail -1
id alex >/dev/null 2>&1 || useradd -m -c "Alex Rivera" -s /bin/bash -G sudo,lpadmin alex
echo 'alex:manvideo1' | chpasswd
install -d /var/lib/AccountsService/icons /var/lib/AccountsService/users
[ -f $S/alex.png ] && install -m 0644 $S/alex.png /var/lib/AccountsService/icons/alex  # optional picture, not in git
printf '[User]\nIcon=/var/lib/AccountsService/icons/alex\nSystemAccount=false\nSession=gnome\n' > /var/lib/AccountsService/users/alex
sed -i 's/^AutomaticLogin=.*/AutomaticLogin=alex/; s/^AutomaticLoginEnable=.*/AutomaticLoginEnable=true/' /etc/gdm3/custom.conf /etc/gdm3/daemon.conf /etc/gdm/custom.conf 2>/dev/null
grep -h AutomaticLogin /etc/gdm3/custom.conf /etc/gdm3/daemon.conf /etc/gdm/custom.conf 2>/dev/null
cp -r "$S/film@man.invalid" /usr/share/gnome-shell/extensions/
install -d -o alex -g alex /home/alex/Pictures /home/alex/Music /home/alex/Documents
runuser -u alex -- dbus-run-session sh -c "
gsettings set org.gnome.shell enabled-extensions \"['man-look@man.invalid', 'man-bar@man.invalid', 'man-blur@man.invalid', 'man-login@man.invalid', 'man-glass@man.invalid', 'man-focus@man.invalid', 'man-widgets@man.invalid', 'film@man.invalid']\"
gsettings set org.gnome.desktop.session idle-delay 0
gsettings set org.gnome.desktop.screensaver lock-enabled false
gsettings set com.man.desktop.glass mode on
gsettings set org.gnome.shell welcome-dialog-last-shown-version '999'
"
echo SETUP DONE
