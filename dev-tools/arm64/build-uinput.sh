#!/bin/bash
# build-uinput.sh: the uinput module for MAN's two ARM64 kernels. Both were built without
# it, and without /dev/uinput keyd (MAN's shortcut keys) cannot run. Only this module is
# built; the kernels stay as they are (no MODVERSIONS, no module signatures).
#   build-uinput.sh arm64 WORKDIR   needs the linux-7.3-rc7 tarball (TARBALL=)
#   build-uinput.sh apple WORKDIR   uses lfs/apple/linux + lfs/apple/build
# Output: uinput.ko in lfs/{arm64,apple}/kernel/lib/modules/VERSION/kernel/drivers/input/misc,
# CONFIG_INPUT_UINPUT=m in the config next to it (for the next full build).
set -euo pipefail
p=$(cd -- "$(dirname -- "$(readlink -f "$0")")/../.." && pwd)
a=$1; W=$2/uinput-$a
L=$p/tools/llvm/root/usr/lib/llvm-19
export PATH=$L/bin:$p/tools/hostbin/root/usr/bin:$HOME/.cargo/bin:$PATH
export LIBCLANG_PATH=$L/lib LD_LIBRARY_PATH=$L/lib:$p/tools/llvm/root/usr/lib/x86_64-linux-gnu
export BISON_PKGDATADIR=$p/tools/hostbin/root/usr/share/bison M4=$p/tools/hostbin/root/usr/bin/m4
D=$p/lfs/$a/kernel; V=$(ls "$D/lib/modules")
rm -rf "$W"; mkdir -p "$W/m"
if [ "$a" = apple ]; then
  K=$p/lfs/apple/linux O=$p/lfs/apple/build
else
  tar -xf "${TARBALL:-$p/clean_root/sources/linux-7.3-rc7.tar.gz}" -C "$W"
  K=$W/linux-7.3-rc7 O=$W/o; mkdir "$O"; cp "$D/config" "$O/.config"
  make -C "$K" O="$O" ARCH=arm64 LLVM=1 LOCALVERSION= -j"$(nproc)" olddefconfig modules_prepare
  # the options must be those of the real kernel, or the module would not fit (RUST_IS_AVAILABLE only says that this PC has Rust)
  diff <(grep -v '^#' "$D/config" | grep -vE "INPUT_UINPUT|RUST_IS_AVAILABLE") <(grep -v '^#' "$O/.config" | grep -vE "INPUT_UINPUT|RUST_IS_AVAILABLE")
fi
[ "$(cat "$O/include/config/kernel.release")" = "$V" ]
cp "$K/drivers/input/misc/uinput.c" "$K/drivers/input/input-compat.h" "$W/m/"
sed -i 's#"\.\./input-compat\.h"#"input-compat.h"#' "$W/m/uinput.c"
echo 'obj-m := uinput.o' > "$W/m/Makefile"
make -C "$K" O="$O" M="$W/m" ARCH=arm64 LLVM=1 LOCALVERSION= KBUILD_MODPOST_WARN=1 modules
llvm-strip --strip-debug "$W/m/uinput.ko"
ref=$(find "$D/lib/modules/$V" -name kpp.ko)
vm() { llvm-objcopy --dump-section .modinfo=/dev/stdout "$1" /dev/null | tr '\0' '\n' | grep ^vermagic; }
[ "$(vm "$ref")" = "$(vm "$W/m/uinput.ko")" ]
# every symbol it needs must be exported by the kernel
for s in $(llvm-nm -u "$W/m/uinput.ko" | awk '{print $2}'); do
  grep -q " __ksymtab_$s$" "$D/System.map" || { echo "not exported: $s"; exit 1; }
done
install -Dm644 "$W/m/uinput.ko" "$D/lib/modules/$V/kernel/drivers/input/misc/uinput.ko"
sed -i 's/^# CONFIG_INPUT_UINPUT is not set/CONFIG_INPUT_UINPUT=m/' "$D/config"
echo "OK $D/lib/modules/$V/kernel/drivers/input/misc/uinput.ko"
