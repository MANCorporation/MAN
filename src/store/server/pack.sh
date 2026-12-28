#!/bin/bash
# pack.sh: ../debs/satchel-store-server.tar.gz with install.sh and the program for x86-64 and ARM64
# computers, linked with musl so that every Linux runs it. Needs cargo-zigbuild and zig (ZIG=folder with bin/).
set -e
cd "$(dirname "$0")"; export PATH="${ZIG:-$HOME/.cache/man-zig/v}/bin:$PATH"; D=$(mktemp -d); trap 'rm -rf "$D"' EXIT
rustup -q target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
cd ..; for a in x86_64 aarch64; do
    CARGO_TARGET_DIR=target/server cargo zigbuild --release -p satchel-store-server --target $a-unknown-linux-musl
done; cd server
P=$D/satchel-store-server; mkdir $P; for a in x86_64 aarch64; do install -m755 ../target/server/$a-unknown-linux-musl/release/satchel-store-server $P/satchel-store-server-$a; done
install -m755 install/install.sh $P/; install -m644 install/{nginx.conf,nginx-http.conf,satchel-store.service} ../shop/data/owner.pub $P/
(cd $P && sha256sum satchel-store-server-* *.conf *.service owner.pub > SHA256SUMS)
mkdir -p ../debs; tar -C $D --owner=0 --group=0 --numeric-owner -czf ../debs/satchel-store-server.tar.gz satchel-store-server; ls -l ../debs/satchel-store-server.tar.gz
