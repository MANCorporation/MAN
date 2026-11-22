#!/bin/bash
# In the live VM: install the new packages.
R=$(dirname "$0")
export DEBIAN_FRONTEND=noninteractive
dpkg -i --force-confnew "$R"/man-system-tools_*.deb "$R"/man-installer_*.deb >/root/prep.log 2>&1; echo "DPKG=$?"
dpkg-query -W man-system-tools man-installer
ls -la /usr/bin/man-chronos /usr/bin/man-disks /usr/lib/udev/rules.d/71-man-chronos.rules
