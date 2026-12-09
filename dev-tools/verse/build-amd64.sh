#!/bin/bash
# build-amd64.sh: build Verse (~/Documents/Verse) for the PC image on the PC itself, against a
# sysroot with the image's development files (Debian 13, WebKitGTK 2.52.6, snapshot 20260923),
# and package it into dev-tools/verse/debs/. The sysroot was made with:
#   mmdebstrap --mode=chrootless --arch=amd64 --variant=extract \
#     --include=libwebkit2gtk-4.1-dev,libgtk-3-dev,libc6-dev,libgcc-14-dev trixie lfs/.vmtest/sysroot-verse-amd64 \
#     "deb [check-valid-until=no] http://snapshot.debian.org/archive/debian/20260923T000000Z trixie main" \
#     "deb [check-valid-until=no] http://snapshot.debian.org/archive/debian-security/20260923T000000Z trixie-security main"
# (vm-build.sh does the same in the PC build VM.)
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd); root=$(cd -- "$here/../.." && pwd)
sysroot=$root/lfs/.vmtest/sysroot-verse-amd64
[ -e "$sysroot/lib" ] || ln -s usr/lib "$sysroot/lib"
[ -e "$sysroot/lib64" ] || ln -s usr/lib64 "$sysroot/lib64"
llvm=$root/tools/llvm/root
export LD_LIBRARY_PATH="$llvm/usr/lib/x86_64-linux-gnu:$llvm/usr/lib/llvm-19/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$here/x86_64-clang" CC_x86_64_unknown_linux_gnu="$here/x86_64-clang"
export PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_SYSROOT_DIR="$sysroot"
export PKG_CONFIG_LIBDIR="$sysroot/usr/lib/x86_64-linux-gnu/pkgconfig:$sysroot/usr/share/pkgconfig"
unset PKG_CONFIG_PATH RUSTFLAGS
cd ~/Documents/Verse
cargo build --release --target x86_64-unknown-linux-gnu
bin=target/x86_64-unknown-linux-gnu/release/verse
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
"$here/build-deb.sh" amd64 "$bin" ~/Documents/Verse "$here/debs/verse_${version}-1man1_amd64.deb"
