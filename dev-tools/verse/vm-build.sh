#!/bin/bash
# vm-build.sh: build and test Verse (~/Documents/Verse) for amd64 in the PC build VM (dev-tools/vm
# bx: overlay of the PC image with Rust and the -dev packages, src/ shared at /mnt/src) and
# package it into dev-tools/verse/debs/.
set -euo pipefail
P=~/Documents/MANRUST; cd $P; S="python3 -I dev-tools/vm/ser.py dev-tools/vm/bx.dbg"
rsync -a --delete --exclude target --exclude .git --exclude debs --exclude 'verse-*' ~/Documents/Verse/ src/verse-build/
rm -f src/verse-build/build.log
timeout 20 $S "rm -rf /w/verse/src /w/verse/ui; cp -a /mnt/src/verse-build/. /w/verse/; touch /w/verse/src/*.rs; cd /w/verse; setsid sh -c 'export PATH=/root/.cargo/bin:\$PATH HOME=/root; { cargo test --release && cargo build --release && cp target/release/verse /mnt/src/verse-build/verse-amd64; echo EXIT=\$?; } > /mnt/src/verse-build/build.log 2>&1' </dev/null >/dev/null 2>&1 & cd /" 8 >/dev/null
until grep -q '^EXIT=' src/verse-build/build.log 2>/dev/null; do sleep 5; done
grep -E '^error|test result|panicked|EXIT' src/verse-build/build.log
grep -q '^EXIT=0' src/verse-build/build.log
dev-tools/verse/build-deb.sh amd64 src/verse-build/verse-amd64 ~/Documents/Verse dev-tools/verse/debs/verse_$(sed -n 's/^version = "\(.*\)"/\1/p' ~/Documents/Verse/Cargo.toml | head -1)-1man1_amd64.deb
