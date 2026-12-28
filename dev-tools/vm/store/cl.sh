S=/tmp/claude-1000/s/328287123715/scratchpad
export SATCHEL_STORE=http://127.0.0.1:8791/store/api SATCHEL_STORE_FILES=http://127.0.0.1:8123 SATCHEL_RUN=/home/kristihack/Documents/MANRUST/src/satchel/target/debug/satchel-run XDG_DATA_DIRS=/usr/local/share:/usr/share:/tmp/claude-1000/s/328287123715/scratchpad/extra
B=/home/kristihack/Documents/MANRUST/src/store/target/gtk/debug/satchel-store
shell "global.v = imports.gi.Clutter.get_default_backend().get_default_seat().create_virtual_device(0); 1" >/dev/null
move() { shell "global.v.notify_absolute_motion(global.get_current_time()*1000, $1, $2); 1" >/dev/null; sleep .15; }
click() { move $1 $2; shell "global.v.notify_button(global.get_current_time()*1000, 1, 1); 1" >/dev/null; sleep .08; shell "global.v.notify_button(global.get_current_time()*1000, 1, 0); 1" >/dev/null; sleep .3; }
wheel() { for i in $(seq $1); do shell "global.v.notify_discrete_scroll(global.get_current_time()*1000, 1, 0); 1" >/dev/null; sleep .05; done; sleep .5; }
size() { shell "global.get_window_actors().filter(a => a.meta_window.get_title()).pop().meta_window.move_resize_frame(false, 0, 30, 1180, $1)" > /dev/null; sleep 1; }
. $STEPS
