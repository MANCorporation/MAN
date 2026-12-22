cd ~/Documents/MANRUST; S=/tmp/claude-1000/s/223133919096/scratchpad
mkdir -p release/test13; OUT_DIR=$PWD/release/test13 ./make-iso.sh "$1" > $S/iso-$2.log 2>&1; echo RC=$? >> $S/iso-$2.log
