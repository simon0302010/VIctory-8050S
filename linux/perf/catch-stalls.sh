#!/usr/bin/env bash
# Catches long frames while the game runs (attach only; never starts or ends
# the game). perf records all CPUs into a ring buffer: CPU samples and every
# context switch, with call stacks (kernel stacks say where a thread went to
# sleep: a futex, mmap_lock, reclaim, ...). When the game's log shows a
# 5-second window whose longest frame is over STALL_MS (400), the last
# seconds of the buffer are written out (at most STALL_MAX dumps, 6).
# Needs kernel.perf_event_paranoid=-1. Copies victory.exe and its base beside
# the dumps, for linux/perf/ours.py and bythread.py.
#
# Usage: linux/perf/catch-stalls.sh <out dir>   (runs until the game ends)
set -u
out=$1; mkdir -p "$out"
logs=~/.local/share/victory-sandbox/runtime/logs
limit=${STALL_MS:-400}; most=${STALL_MAX:-6}
while ! pgrep -f '[v]ictory.exe run' >/dev/null; do sleep 2; done
sleep 20
log=$logs/$(cat $logs/latest.txt)
cp ~/.local/share/victory-sandbox/runtime/victory.exe "$out/"
for p in $(pgrep -f '[v]ictory.exe'); do grep -i 'victory.exe' /proc/$p/maps 2>/dev/null | head -1 | sed "s/^/$p /"; done > "$out/maps.txt"
perf record --overwrite --switch-output=signal -m 32M -a -g -F 499 -e cpu-clock -e context-switches \
    -o "$out/ring.data" > "$out/perf.txt" 2>&1 &
perf_pid=$!
seen=$(wc -l < "$log"); dumps=0
while pgrep -f '[v]ictory.exe run' >/dev/null && [ $dumps -lt $most ]; do
    sleep 1
    now=$(wc -l < "$log")
    long=$(sed -n "$((seen + 1)),${now}p" "$log" | sed 's/\x1b\[[0-9;]*m//g' \
        | grep -oE 'single frames: .*longest [0-9.]+' | grep -oE '[0-9.]+$' | sort -n | tail -1)
    seen=$now
    if [ -n "$long" ] && [ "${long%.*}" -ge "$limit" ]; then
        kill -USR2 $perf_pid
        dumps=$((dumps + 1))
        echo "$(date +%H:%M:%S) longest frame $long ms: dump $dumps" | tee -a "$out/stalls.txt"
    fi
done
kill -INT $perf_pid 2>/dev/null; wait $perf_pid 2>/dev/null
# The last dump at exit is the end of the run, not a stall: kept, named so.
ls "$out"/ring.data.* 2>/dev/null | tail -1 | xargs -r -I{} mv {} "$out/at-exit.data"
echo "dumps: $dumps"
