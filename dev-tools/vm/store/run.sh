#!/bin/bash
# run.sh SECONDS < script : runs a script as root in the test computer, prints its output, stops when it is done
V=/tmp/claude-1000/s/328287123715/scratchpad/vm; N=job$$-$RANDOM; cat > $V/share/$N; 
python3 ~/Documents/MANRUST/dev-tools/vm/ser.py $V/s1 "(bash /mnt/s/$N > /mnt/s/$N.out 2>&1; touch /mnt/s/$N.done) & " 0.3 >/dev/null
for i in $(seq $(($1*4))); do [ -e $V/share/$N.done ] && break; sleep .25; done; [ -e $V/share/$N.done ] || echo "(still running)"; cat $V/share/$N.out
