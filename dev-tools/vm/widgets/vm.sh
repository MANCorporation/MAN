#!/bin/bash
# vm.sh SCRIPT: run bar-debs/SCRIPT as root in the test desktop, print its output as soon as it is there
S=/tmp/claude-1000/s/223133919096/scratchpad; cd ~/Documents/MANRUST/dev-tools/vm; rm -f $S/bar-debs/vm.out
timeout 5 python3 -I ser.py bf.dbg "bash /mnt/debs/$1 > /mnt/debs/vm.tmp 2>&1; mv /mnt/debs/vm.tmp /mnt/debs/vm.out" 1 >/dev/null 2>&1
for i in $(seq ${2:-40}); do [ -f $S/bar-debs/vm.out ] && break; sleep .5; done; cat $S/bar-debs/vm.out
