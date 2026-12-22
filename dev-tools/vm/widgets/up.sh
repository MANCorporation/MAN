#!/bin/bash
# up.sh: build both packages, install them in the test desktop, log in again, picture -> $S/w.png
S=/tmp/claude-1000/s/223133919096/scratchpad; cd ~/Documents/MANRUST/src || exit 1
bash man-widgets/build-deb.sh & a=$!
python3 man-desktop/build.py $S/up2 man-desktop/debs/man-desktop-shell_1.16_all.deb >$S/build.log 2>&1; grep -q "^built" $S/build.log || { tail $S/build.log; exit 1; }
wait $a || exit 1
cp man-widgets/debs/man-widgets_1.2_all.deb man-desktop/debs/man-desktop-shell_1.16_all.deb $S/bar-debs/ || exit 1
cd ~/Documents/MANRUST/dev-tools/vm; rm -f $S/bar-debs/up.out
timeout 5 python3 -I ser.py bf.dbg 'bash /mnt/debs/up.sh > /mnt/debs/up.tmp 2>&1; mv /mnt/debs/up.tmp /mnt/debs/up.out' 1 >/dev/null 2>&1
for i in $(seq 50); do [ -f $S/bar-debs/up.out ] && break; sleep 1; done
grep -vE 'dbus-daemon|KMS thread|geolocation|bolt|connection to the bus' $S/bar-debs/up.out
timeout 5 python3 -I $S/qmp.py bf.qmp "sendkey esc" >/dev/null; sleep 2; python3 -I shot.py bf.mon $S/w.png
