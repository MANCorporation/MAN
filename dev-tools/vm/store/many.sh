# many.sh N…: runs stN.sh, each in its own hidden desktop
S=/tmp/claude-1000/s/328287123715/scratchpad; J=
for n in "$@"; do (W=$S/shots/t$n; rm -rf $W; mkdir -p $W; sed "s#satch-0#satch-t$n#g; s#SIZE=\"#STEPS=\"$S/st$n.sh\" SIZE=\"#" ~/Documents/MANRUST/src/satchel/test/desktop.sh > $W/d.sh; chmod +x $W/d.sh; SIZE=${SIZE:-1200x1360} LOOK=${LOOK:-prefer-dark} $W/d.sh $W $S/cl.sh > $W/log 2>&1) & J="$J $!"; done; wait $J
for n in "$@"; do echo "== $n"; grep -hvE '^(dbus|\(|\*\*|SpiR|goa|gnome-shell-cal|A conn|discover)|^$' $S/shots/t$n/log $S/shots/t$n/shop.log | head -12; done
