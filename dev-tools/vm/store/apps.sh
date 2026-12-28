A=/home/kristihack/Documents/satchel-apps/target/release
one() { n=$1; shift; mkdir -p $W/data; env "$@" & P=$!; sleep 3; shot $n; kill $P; sleep .6; }
one tea TEA_DEMO=1 $A/teatime
one fold FOLD_DEMO=1 $A/fold
one palette $A/palette
one breathe BREATHE_DEMO=1 $A/breathe
