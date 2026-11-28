#!/usr/bin/env bash
# Runs the title in victory-sandbox up to the intro's 3D scene (Enter pressed
# every 5 s through VICTORY_KEYS, which needs a `diagnostics` build), lets it
# play until LINES frame-rate lines with 100+ draws a frame were logged, ends
# it and prints a summary of those lines. Extra VICTORY_* switches come from
# the environment, e.g.:
#
#   VICTORY_MAP_THREADS=1 linux/bench-scene.sh map1
#   BENCH_RUN_ARGS=--rt linux/bench-scene.sh rt   (more arguments for `victory-sandbox run`)
#
# Usage: bench-scene.sh <label> [lines]   (lines: 10 unless given)
set -u
# Test runs keep their own saves (a copy of the 2026-11-28 morning state, at
# the intro), so they start at the same scene whatever the player's own
# progress (victory-sandbox lets an environment VICTORY_DATA_DIR win).
export VICTORY_DATA_DIR=${VICTORY_DATA_DIR:-'Z:\victory\state-bench'}
label=${1:-run}
lines=${2:-10}
logs=~/.local/share/victory-sandbox/runtime/logs
old=$(cat "$logs/latest.txt" 2>/dev/null)
# BENCH_KEYS replaces the key script (VICTORY_KEYS syntax, e.g. a held key
# `60-120:W`); linux/bench-city.sh uses it.
keys=${BENCH_KEYS:-$(seq 10 5 200 | sed 's/$/:Enter/' | paste -sd,)}

# (The renderer patches come from victory's Linux defaults, apps/victory/src/main.rs.)

audio=--no-audio; [ "${BENCH_AUDIO:-0}" = 1 ] && audio=--audio   # sound off unless asked
VICTORY_KEYS=$keys timeout 600 victory-sandbox run $audio ${BENCH_RUN_ARGS:-} >/dev/null 2>&1 &
runner=$!

# Memory every 5 s (step 2 of the 2026-11-28 plan): the game's resident and
# swapped-out memory (the process with the most), the system's swap-ins.
memlog=$(mktemp)
(
    while kill -0 "$runner" 2>/dev/null; do
        pid=$(pgrep -f '[v]ictory.exe run' | while read -r p; do
            echo "$(awk '/VmRSS/ {print $2}' /proc/$p/status 2>/dev/null || echo 0) $p"; done | sort -n | tail -1 | cut -d' ' -f2)
        if [ -n "$pid" ]; then
            rss=$(awk '/VmRSS/ {print $2}' /proc/$pid/status 2>/dev/null)
            swp=$(awk '/VmSwap/ {print $2}' /proc/$pid/status 2>/dev/null)
            avail=$(awk '/MemAvailable/ {print $2}' /proc/meminfo)
            pin=$(awk '/pswpin/ {print $2}' /proc/vmstat)
            echo "${rss:-0} ${swp:-0} $avail $pin" >> "$memlog"
        fi
        sleep 5
    done
) &
sampler=$!

in_game() { grep -cE 'INFO.*victory_gpu::host.* fps, .* [0-9]{3,} draws/frame' "$1" 2>/dev/null; true; }
log=""
for _ in $(seq 1 200); do
    # The game ended (window closed, crash): stop waiting.
    kill -0 "$runner" 2>/dev/null || break
    now=$(cat "$logs/latest.txt" 2>/dev/null)
    if [ "$now" != "$old" ]; then
        log=$logs/$now
        [ "$(in_game "$log")" -ge "$lines" ] 2>/dev/null && break
    fi
    sleep 3
done
pkill -f '[v]ictory.exe run'
wait "$runner" 2>/dev/null

[ -n "$log" ] || { echo "$label: no log"; exit 1; }
sed 's/\x1b\[[0-9;]*m//g' "$log" \
  | grep -E 'INFO victory_gpu::host: [0-9.]+ fps, .* [0-9]{3,} draws/frame' \
  | sed -E 's/.* ([0-9.]+) ms\/frame \(([0-9.]+) preparing: copies ([0-9.]+) ms [0-9.]+ MB, textures ([0-9.]+) ms .*; ([0-9.]+) on the GPU.*/\1 \2 \3 \4 \5/' \
  | awk -v label="$label" -v file="$log" '
      { n++; ms[n]=$1; p+=$2; c+=$3; t+=$4; g+=$5; s+=$1 }
      END {
        if (!n) { print label ": no in-game lines in " file; exit }
        asort(ms); med = ms[int((n+1)/2)]
        printf "%s: %d lines, ms/frame mean %.0f median %.0f; per frame preparing %.0f (copies %.0f, textures %.0f), GPU %.0f\n  %s\n",
               label, n, s/n, med, p/n, c/n, t/n, g/n, file
      }'
# Single frames (the "single frames" lines, from the first in-game line on):
# the frame-rate lines are 5 s averages and hide hitches.
sed 's/\x1b\[[0-9;]*m//g' "$log" \
  | awk '/victory_gpu::host: [0-9.]+ fps, .* [0-9]{3,} draws\/frame/ { game = 1 }
         game && /single frames: / {
           match($0, /single frames: ([0-9]+)/, a); n += a[1]
           match($0, /p99 ([0-9.]+)/, b); p99[++k] = b[1]
           match($0, /longest ([0-9.]+)/, c); if (c[1] + 0 > worst) worst = c[1] + 0
           match($0, /over 100 ms ([0-9]+)/, d); o100 += d[1]
           match($0, /over 250 ms ([0-9]+)/, e); o250 += e[1]
           match($0, /over 500 ms ([0-9]+)/, f); o500 += f[1]
         }
         END {
           if (!k) exit
           asort(p99)
           printf "  single frames: %d, median of the 5 s p99s %.0f ms, longest %.0f ms; over 100 ms %d, over 250 ms %d, over 500 ms %d\n",
                  n, p99[int((k + 1) / 2)], worst, o100, o250, o500
         }'
kill "$sampler" 2>/dev/null
awk 'NR == 1 { pin0 = $4 } { if ($1 > rss) rss = $1; if ($2 > swp) swp = $2; if (!avail || $3 < avail) avail = $3; pin = $4 }
     END { if (NR) printf "  memory: game resident at most %.1f GB, swapped out at most %.1f GB, least available %.1f GB, swap-ins %d MB\n",
                          rss / 1048576, swp / 1048576, avail / 1048576, (pin - pin0) * 4 / 1024 }' "$memlog"
rm -f "$memlog"
