#!/usr/bin/env bash
# One measured play session (the user drives): the game on the user's own
# save, the stall catcher beside it (linux/perf/catch-stalls.sh: perf dumps of
# every 5 s window with a frame over STALL_MS), F8 = capture key (the next two
# frames: screenshot + every op, into logs/<label>), and the game closed
# MINUTES after the world loaded (first frame line with 1,000+ draws).
# Sound off unless DRIVE_AUDIO=1 (the user's rule: off unless they ask).
#
# Usage: linux/drive.sh <label> [minutes]
set -u
label=${1:-drive}; minutes=${2:-10}
# DRIVE_ALERT=<seconds>: a loud alarm first, the game that many seconds later
# (the user comes to the PC meanwhile).
if [ -n "${DRIVE_ALERT:-}" ]; then
    for _ in 1 2 3; do pw-play --volume 1.0 /usr/share/sounds/freedesktop/stereo/alarm-clock-elapsed.oga 2>/dev/null; done
    sleep "$DRIVE_ALERT"
fi
logs=~/.local/share/victory-sandbox/runtime/logs
mkdir -p "$logs/$label"
old=$(cat "$logs/latest.txt" 2>/dev/null)
STALL_MAX=${STALL_MAX:-12} linux/perf/catch-stalls.sh "$logs/$label/perf" > "$logs/$label/stalls.out" 2>&1 &
catcher=$!
audio=--no-audio; [ "${DRIVE_AUDIO:-0}" = 1 ] && audio=--audio
VICTORY_CAPTURE="Z:\\victory\\logs\\$label" VICTORY_CAPTURE_KEY=0x77 VICTORY_PANEL=1 \
    victory-sandbox run $audio >/dev/null 2>&1 &
runner=$!
# The run's log, once it exists.
while [ "$(cat "$logs/latest.txt" 2>/dev/null)" = "$old" ] && kill -0 $runner 2>/dev/null; do sleep 2; done
log=$logs/$(cat "$logs/latest.txt")
echo "log: $log"
# Memory every 2 s: UTC time (as the log), MemAvailable MB, swap-ins and -outs
# (pages since the last line), the game's resident and swapped-out MB, and how
# often an allocation had to reclaim or compact memory itself since the last line.
(
    read -r _ i0 < <(grep pswpin /proc/vmstat); read -r _ o0 < <(grep pswpout /proc/vmstat)
    vm() { awk -v k="$1" '$1 ~ k {s += $2} END {print s + 0}' /proc/vmstat; }
    a0=$(vm '^allocstall_'); c0=$(vm '^compact_stall$')
    while kill -0 $runner 2>/dev/null; do
        sleep 2
        read -r _ i1 < <(grep pswpin /proc/vmstat); read -r _ o1 < <(grep pswpout /proc/vmstat)
        a1=$(vm '^allocstall_'); c1=$(vm '^compact_stall$')
        pid=$(pgrep -f '[v]ictory.exe run' | while read -r p; do echo "$(awk '/VmRSS/ {print $2}' /proc/$p/status 2>/dev/null || echo 0) $p"; done | sort -n | tail -1 | cut -d' ' -f2)
        rss=0; swp=0
        [ -n "$pid" ] && { rss=$(awk '/VmRSS/ {print int($2/1024)}' /proc/$pid/status 2>/dev/null); swp=$(awk '/VmSwap/ {print int($2/1024)}' /proc/$pid/status 2>/dev/null); }
        echo "$(date -u +%H:%M:%S) avail $(awk '/MemAvailable/ {print int($2/1024)}' /proc/meminfo) swapin $((i1 - i0)) swapout $((o1 - o0)) rss ${rss:-0} swapped ${swp:-0} allocstall $((a1 - a0)) compactstall $((c1 - c0))"
        i0=$i1; o0=$o1; a0=$a1; c0=$c1
    done
) > "$logs/$label/memory.txt" &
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
