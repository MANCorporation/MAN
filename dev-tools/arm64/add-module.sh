#!/bin/bash
# add-module.sh IMAGE.img MODULE.ko PATH-UNDER-kernel/: puts one kernel module into an ext4 system image
# that no program uses, and refreshes the module index with depmod. No root, no VM.
#   add-module.sh lfs/arm64/man-gnome-arm64.img lfs/arm64/kernel/lib/modules/*/kernel/drivers/input/misc/uinput.ko drivers/input/misc
set -euo pipefail; PATH=$PATH:/sbin:/usr/sbin
i=$1 ko=$2 sub=$3; n=$(basename "$ko")
V=$(modinfo -F vermagic "$ko" | cut -d' ' -f1); base=/usr/lib/modules/$V
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT; mkdir -p "$t/usr/lib/modules" # rdump makes the last folder itself
debugfs -R "rdump $base $t/usr/lib/modules" "$i" 2>/dev/null
[ -s "$t$base/modules.dep" ] || { echo "$i has no $base" >&2; exit 1; }
before=$(find "$t$base" -name '*.ko*' | wc -l); cp -a "$t$base" "$t/old"
install -Dm644 "$ko" "$t$base/kernel/$sub/$n"
ln -s usr/lib "$t/lib"; depmod -b "$t" "$V"
{ debugfs -R "stat $base/kernel/$sub/$n" "$i" 2>/dev/null | grep -q Inode && echo "rm $base/kernel/$sub/$n"
  echo "write $t$base/kernel/$sub/$n $base/kernel/$sub/$n"; echo "sif $base/kernel/$sub/$n mode 0100644"
  echo "sif $base/kernel/$sub/$n uid 0"; echo "sif $base/kernel/$sub/$n gid 0"
  for f in "$t$base"/modules.*; do b=${f##*/}; cmp -s "$f" "$t/old/$b" && continue
    [ -e "$t/old/$b" ] && echo "rm $base/$b"
    echo "write $f $base/$b"; echo "sif $base/$b mode 0100644"; echo "sif $base/$b uid 0"; echo "sif $base/$b gid 0"; done; } > "$t/cmds"
debugfs -w -f "$t/cmds" "$i" > "$t/log" 2>&1
mkdir "$t/new"; debugfs -R "rdump $base $t/new" "$i" 2>/dev/null
diff -r "$t$base" "$t/new/$V"
e2fsck -fn "$i" > "$t/fsck" 2>&1 || { cat "$t/fsck"; exit 1; }
echo "$i: $n added ($before -> $(find "$t/new" -name '*.ko*' | wc -l) modules), $(grep -c "$n" "$t/new/$V/modules.dep") line in modules.dep, disk check ok"
grep uinput "$t/new/$V/modules.devname" || true
