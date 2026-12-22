dpkg -i /mnt/debs/man-desktop-shell_1.15_all.deb /mnt/debs/man-widgets_1.1_all.deb >/tmp/up.log 2>&1; echo DPKG=$?
cat > /tmp/lay.py <<'P'
import json,subprocess
w=lambda i,n,p='sidebar',x=0,y=0:{'id':i,'widget':'com.man.widget.'+n,'place':p,'x':x,'y':y}
g=lambda i,n,x,y:{'id':i,'widget':'com.man.gallery.'+n,'place':'desktop','x':x,'y':y}
l=[w('a1','clock'),w('a2','weather'),w('a3','calendar'),w('a4','music'),w('a5','system'),
 w('b1','clock','desktop',40,40),w('b2','calendar','desktop',380,40),w('b3','system','desktop',740,40),w('b4','music','desktop',1120,40),
 w('b5','notes','desktop',40,380),w('b6','photos','desktop',380,400),w('b7','weather','desktop',830,420),
 g('g1','calculator',40,700),g('g2','countdown',380,740),g('g3','moon',830,720),g('g4','worldclock',1200,700)]
subprocess.run(['gsettings','set','com.man.desktop.widgets','layout',json.dumps(l)])
P
runuser -u alex -- dbus-run-session python3 /tmp/lay.py
W=/home/alex/.local/share/man-widgets; mkdir -p $W/widgets $W/data
for f in /mnt/debs/gal13/*.widget; do i=$(basename $f | sed 's/-1.0.widget//'); rm -rf $W/widgets/$i; mkdir $W/widgets/$i; python3 -m zipfile -e $f $W/widgets/$i; done
for i in a2 b7; do echo '{"settings":{"place":{"name":"Prague","latitude":50.09,"longitude":14.42}},"storage":{}}' > $W/data/$i.json; done
echo '{"settings":{},"storage":{"text":"Bring the blue folder on Friday."}}' > $W/data/b5.json
cp /mnt/debs/cover-purple.png /home/alex/Pictures/; chown -R alex: /home/alex/.local /home/alex/Pictures
systemctl restart gdm; sleep 5; for i in $(seq 20); do pgrep -u alex -f man-widgets-host >/dev/null && break; sleep 1; done; echo HOST=$?; sleep 6; sleep 5
U=$(id -u alex); (setsid runuser -u alex -- env DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$U/bus XDG_RUNTIME_DIR=/run/user/$U python3 /mnt/debs/mpris-mock.py 'Night Drive' file:///home/alex/Pictures/cover-purple.png Playing >/dev/null 2>&1 &)
sleep 3
journalctl -b _COMM=gnome-shell --since "-40s" --no-pager -o cat | grep -iE "error|widgets|glass" | head -20
