#!/bin/bash
# TEST ONLY (not shipped): the kernel's virtual camera "vivid" (+ v4l2-tpg,
# videobuf2-dma-contig) for the MAN kernel, so a VM has a camera to test
# Settings -> Users -> Profile Picture -> Camera.
# Run INSIDE the LFS chroot:  bash build-vivid.sh  -> /sources/man-vivid/*.ko
# In the VM: insmod v4l2-tpg.ko; insmod videobuf2-dma-contig.ko; insmod vivid.ko n_devs=1 node_types=0x1 input_types=0x0
set -eo pipefail
export PATH=/usr/local/bin:/usr/bin:/usr/sbin:/tools/bin
K=/sources/linux-build-gnome51; W=/sources/man-vivid
rm -rf $W; mkdir -p $W/b
cp $K/drivers/media/test-drivers/vivid/*.[ch] $W/b/
rm -f $W/b/*.mod.c $W/b/vivid-cec.c $W/b/vivid-osd.c
cp $K/drivers/media/common/v4l2-tpg/*.c $W/b/
rm -f $W/b/*.mod.c
cp $K/drivers/media/common/videobuf2/videobuf2-dma-contig.c $W/b/
cat > $W/b/Kbuild <<'MK'
obj-m += v4l2-tpg.o videobuf2-dma-contig.o vivid.o
v4l2-tpg-objs := v4l2-tpg-core.o v4l2-tpg-colors.o
vivid-objs := vivid-core.o vivid-ctrls.o vivid-vid-common.o vivid-vbi-gen.o \
		vivid-vid-cap.o vivid-vid-out.o vivid-kthread-cap.o vivid-kthread-out.o \
		vivid-radio-rx.o vivid-radio-tx.o vivid-radio-common.o \
		vivid-rds-gen.o vivid-sdr-cap.o vivid-vbi-cap.o vivid-vbi-out.o \
		vivid-meta-cap.o vivid-meta-out.o \
		vivid-kthread-touch.o vivid-touch-cap.o
ccflags-y += -DCONFIG_VIDEO_VIVID_MAX_DEVS=8 -I$(src)
MK
make -C $K M=$W/b modules
for m in v4l2-tpg videobuf2-dma-contig vivid; do strip --strip-debug -o $W/$m.ko $W/b/$m.ko; done
ls -la $W/*.ko
echo VIVID BUILT
