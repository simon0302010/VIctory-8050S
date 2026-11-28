#!/usr/bin/env bash
# Records 20 s system-wide with perf while the player's own game runs (never
# starts or ends it). Copies victory.exe and the module bases beside the data
# so linux/perf/ours.py and bythread.py can name our functions.
# Usage: linux/perf/record-play.sh <out dir> [seconds]  (needs kernel.perf_event_paranoid=-1)
set -u
out=$1; secs=${2:-20}
mkdir -p "$out"
pgrep -f '[v]ictory.exe run' >/dev/null || { echo "no game running"; exit 1; }
cp ~/.local/share/victory-sandbox/runtime/victory.exe "$out/"
: > "$out/maps.txt"
for p in $(pgrep -f '[v]ictory.exe'); do
    grep -i 'victory.exe' /proc/$p/maps 2>/dev/null | head -1 | sed "s/^/$p /" >> "$out/maps.txt"
done
logs=~/.local/share/victory-sandbox/runtime/logs
echo "log $(cat $logs/latest.txt), from $(date +%H:%M:%S)" > "$out/when.txt"
perf record -a -F 1999 -o "$out/perf.data" -- sleep "$secs" 2>&1 | tail -2
echo "to $(date +%H:%M:%S)" >> "$out/when.txt"
