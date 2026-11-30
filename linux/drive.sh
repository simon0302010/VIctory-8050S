#!/usr/bin/env bash
# One measured play session (the user drives): the game on the user's own
# save, the stall catcher beside it (linux/perf/catch-stalls.sh: perf dumps of
# every 5 s window with a frame over STALL_MS), F8 = capture key (the next two
# frames: screenshot + every op, into logs/<label>), and the game closed
# MINUTES after the world loaded (first frame line with 1,000+ draws).
#
# Usage: linux/drive.sh <label> [minutes]   (sound on unless DRIVE_AUDIO=0)
set -u
label=${1:-drive}; minutes=${2:-10}
logs=~/.local/share/victory-sandbox/runtime/logs
mkdir -p "$logs/$label"
old=$(cat "$logs/latest.txt" 2>/dev/null)
STALL_MAX=${STALL_MAX:-12} linux/perf/catch-stalls.sh "$logs/$label/perf" > "$logs/$label/stalls.out" 2>&1 &
catcher=$!
audio=--audio; [ "${DRIVE_AUDIO:-1}" = 0 ] && audio=--no-audio
VICTORY_CAPTURE="Z:\\victory\\logs\\$label" VICTORY_CAPTURE_KEY=0x77 VICTORY_PANEL=1 \
    victory-sandbox run $audio >/dev/null 2>&1 &
runner=$!
# The run's log, once it exists.
while [ "$(cat "$logs/latest.txt" 2>/dev/null)" = "$old" ] && kill -0 $runner 2>/dev/null; do sleep 2; done
log=$logs/$(cat "$logs/latest.txt")
echo "log: $log"
# The world: a frame line with 1,000 draws or more.
until sed 's/\x1b\[[0-9;]*m//g' "$log" 2>/dev/null | grep -aqE '[0-9]{4,} draws'; do
    kill -0 $runner 2>/dev/null || break
    sleep 2
done
echo "$(date +%H:%M:%S) world loaded; closing in $minutes min"
end=$(( $(date +%s) + minutes * 60 ))
while [ "$(date +%s)" -lt $end ] && kill -0 $runner 2>/dev/null; do sleep 5; done
pkill -f '[v]ictory.exe run'
wait $runner 2>/dev/null
wait $catcher 2>/dev/null
echo "done: $log"; cat "$logs/$label/perf/stalls.txt" 2>/dev/null
