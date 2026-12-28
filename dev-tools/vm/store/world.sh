# starts the test server and files; sets variables
rm -rf /tmp/claude-1000/s/328287123715/scratchpad/sdata; O=$(cat ~/Documents/MANRUST/src/store/shop/data/owner.pub)
~/Documents/MANRUST/src/store/target/release/satchel-store-server /tmp/claude-1000/s/328287123715/scratchpad/sdata $O 127.0.0.1:8791 > /tmp/claude-1000/s/328287123715/scratchpad/server.log 2>&1 & echo $! > /tmp/claude-1000/s/328287123715/scratchpad/pids
(cd /tmp/claude-1000/s/328287123715/scratchpad/shelf && exec python3 -m http.server 8123 --bind 127.0.0.1 > /tmp/claude-1000/s/328287123715/scratchpad/files.log 2>&1) & echo $! >> /tmp/claude-1000/s/328287123715/scratchpad/pids
