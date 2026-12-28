export ATELIER=1 SATCHEL_KEY=$S/anna.key; cp -r $S/Tea2 $W/Tea2; rm -rf $W/Tea2/store/2.png
. /home/kristihack/Documents/MANRUST/dev-tools/vm/buildenv.sh; export PATH=/home/kristihack/.cargo/bin:$PATH CARGO_HOME=/home/kristihack/.cargo RUSTUP_HOME=/home/kristihack/.rustup CARGO_TARGET_DIR=/home/kristihack/Documents/satchel-apps/target
sed -i 's/version = "1.0"/version = "1.0.1"/' $W/Tea2/satchel.toml
(cd $W/Tea2 && /home/kristihack/Documents/satchel-sdk/target/release/satchel build > $W/b.log 2>&1)
/home/kristihack/Documents/atelier/target/debug/atelier $W/Tea2 2> $W/shop.log & sleep 6; size 1100; shell "global.k = imports.gi.Clutter.get_default_backend().get_default_seat().create_virtual_device(1); 1" >/dev/null
key() { shell "global.k.notify_keyval(global.get_current_time()*1000, $1, $2); 1" >/dev/null; }
chord() { key 0xffe3 1; key 0xffe9 1; key 0x70 1; key 0x70 0; key 0xffe9 0; key 0xffe3 0; }
move 500 600; chord; sleep 2; shot p1
click 803 894; for i in $(seq 60); do sleep .5; /home/kristihack/Documents/satchel-sdk/target/release/satchel store 2>/dev/null | grep -q '1.0.1' && break; done; echo "sent after $i"; sleep .7; shot q1
click 1065 1052; click 900 1052; sleep 2; shot q2
