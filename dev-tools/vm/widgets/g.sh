S=/tmp/claude-1000/s/223133919096/scratchpad; echo "$1" > $S/bar-debs/args.sh; bash $S/vm.sh gset.sh; sleep ${3:-2}; cd ~/Documents/MANRUST/dev-tools/vm; python3 -I shot.py bf.mon $S/$2.png
