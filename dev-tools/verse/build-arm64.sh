#!/bin/bash
# build-arm64.sh: cross-build Verse (~/Documents/Verse) for ARM64 on the PC and package it into
# dev-tools/verse/debs/. The sysroot lfs/arm64/sysroot-verse holds the arm64 development files
# from the same Debian snapshot as the ARM and Apple images (20261101), made with:
#   mmdebstrap --mode=chrootless --arch=arm64 --variant=extract \
#     --include=libwebkit2gtk-4.1-dev,libgtk-3-dev,libc6-dev,libgcc-16-dev sid lfs/arm64/sysroot-verse \
#     "deb [check-valid-until=no] http://snapshot.debian.org/archive/debian/20261101T000000Z sid main"
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd); root=$(cd -- "$here/../.." && pwd)
sysroot=$root/lfs/arm64/sysroot-verse
# The packages are only unpacked, so the merged-/usr link libc.so names is made here.
[ -e "$sysroot/lib" ] || ln -s usr/lib "$sysroot/lib"
llvm=$root/tools/llvm/root
export LD_LIBRARY_PATH="$llvm/usr/lib/x86_64-linux-gnu:$llvm/usr/lib/llvm-19/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$here/aarch64-clang" CC_aarch64_unknown_linux_gnu="$here/aarch64-clang"
export PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_SYSROOT_DIR="$sysroot"
export PKG_CONFIG_LIBDIR="$sysroot/usr/lib/aarch64-linux-gnu/pkgconfig:$sysroot/usr/share/pkgconfig"
unset PKG_CONFIG_PATH RUSTFLAGS
cd ~/Documents/Verse
cargo build --release --target aarch64-unknown-linux-gnu
bin=target/aarch64-unknown-linux-gnu/release/verse
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
"$here/build-deb.sh" arm64 "$bin" ~/Documents/Verse "$here/debs/verse_${version}-1man1_arm64.deb"
