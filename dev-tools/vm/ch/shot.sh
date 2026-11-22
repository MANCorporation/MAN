#!/bin/bash
# shot.sh NAME : screendump of VM $VM (default I) into the scratchpad as NAME.png
S=/tmp/claude-1000/-home-kristihack-Documents-MANRUST/0c0b0fa6-6775-4e08-807e-b729742e5142/scratchpad
cd "$(dirname "$0")"; rm -f $S/$1.ppm
python3 -I mon.py ${VM:-I}.mon screendump $S/$1.ppm; sleep 1; python3 -I ppm2png.py $S/$1.ppm $S/$1.png; rm -f $S/$1.ppm
