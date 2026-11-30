#!/bin/sh
# Kernel memory settings for play sessions. A MITIGATION, not the fix (the fix
# is the game needing less memory and no GPU-memory allocation on a frame's path).
#   sudo linux/tune-memory.sh        apply (old values saved in /run/victory-memory.prev)
#   sudo linux/tune-memory.sh undo   put the saved values back (a reboot does too)
# Why (drive 3, 2026-11-30, linux/perf/stall-waits.py on the 4 s freeze): two of
# our threads sat inside a GPU-memory ioctl in the kernel's direct reclaim (zswap
# writing compressed pages to the swap partition, throttled by the disk's
# writeback throttle) and direct compaction; everything else waited for them.
# With only 66 MB kept free the kernel reclaims inside whoever allocates. These
# settings make kswapd keep about 1 GB free in the background, stop zswap's
# shrinker from writing to disk inside an allocation, and take the throttle off.
set -e
prev=/run/victory-memory.prev
zs=/sys/module/zswap/parameters/shrinker_enabled
if [ "$1" = undo ]; then
    [ -r $prev ] || { echo "nothing saved in $prev"; exit 1; }
    . $prev
    sysctl -w vm.min_free_kbytes="$MIN_FREE" vm.watermark_scale_factor="$SCALE"
    [ -w $zs ] && echo "$ZSWAP_SHRINKER" > $zs
    for q in /sys/block/nvme*/queue/wbt_lat_usec; do [ -w "$q" ] && echo "$WBT" > "$q"; done
    exit 0
fi
[ -e $prev ] || cat > $prev <<P
MIN_FREE=$(sysctl -n vm.min_free_kbytes)
SCALE=$(sysctl -n vm.watermark_scale_factor)
ZSWAP_SHRINKER=$(cat $zs 2>/dev/null || echo Y)
WBT=$(cat /sys/block/nvme0n1/queue/wbt_lat_usec 2>/dev/null || echo 2000)
P
sysctl -w vm.min_free_kbytes=524288 vm.watermark_scale_factor=200
[ -w $zs ] && echo N > $zs
for q in /sys/block/nvme*/queue/wbt_lat_usec; do [ -w "$q" ] && echo 0 > "$q"; done
echo "applied; undo: sudo $0 undo"
