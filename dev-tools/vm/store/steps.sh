$B com.mancorporation.fold 2> $W/shop.log & sleep 4; size 1500
shot s1
click 1125 145; sleep .7; shot s2; sleep 2.6; shot s3
ls -la $HOME/Satchels; $SATCHEL_RUN --list | grep -A14 '"state"'
$B --check; echo "check: $?"
