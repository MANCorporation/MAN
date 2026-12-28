$SATCHEL_RUN --store $S/shelf/com.mancorporation.fold-1.0.satch; $SATCHEL_RUN --store $S/shelf/com.mancorporation.palette-1.0.satch
export SATCHEL_STORE_FILES=http://127.0.0.1:8124
$B 2> $W/shop.log & sleep 4; size 900; click 80 155; sleep 1; shot b1
sleep 1; shot b2; click 80 155; sleep 1; shot b3
