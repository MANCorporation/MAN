export SATCHEL_STORE=http://127.0.0.1:8791/store/api SATCHEL_STORE_FILES=http://127.0.0.1:8123 SATCHEL_RUN=/home/kristihack/Documents/MANRUST/src/satchel/target/debug/satchel-run XDG_DATA_DIRS=/usr/local/share:/usr/share:/tmp/claude-1000/s/328287123715/scratchpad/extra
B=/home/kristihack/Documents/MANRUST/src/store/target/gtk/debug/satchel-store
$B 2> $W/shop.log & sleep 4
size() { shell "global.get_window_actors().filter(a => a.meta_window.get_title()).pop().meta_window.move_resize_frame(false, 10, 40, 1180, $1)" > /dev/null; sleep 1; }
size ${TALL:-1900}; shot discover
$B com.mancorporation.teatime; sleep 2; shot app
