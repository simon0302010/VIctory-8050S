#!/usr/bin/env bash
# exp.sh <label> <frame> [lines]: intro run with whole-texture snapshots of the lit scene (1280x720 f10)
# after every draw at <frame>; extra VICTORY_* from the environment (e.g. VICTORY_CODE_PATCH).
label=$1; frame=$2; lines=${3:-22}
logs=~/.local/share/victory-sandbox/runtime/logs
rm -rf "$logs/$label"; mkdir -p "$logs/$label"
cd /home/simon/Dokumente/Rust/victory/VIctory-Belobug-AMD
VICTORY_CAPTURE="Z:\\victory\\logs\\$label" VICTORY_CAPTURE_FRAMES=$frame \
VICTORY_THIN=0 VICTORY_BIND_CACHE=0 VICTORY_TRACE_AFTER=1 VICTORY_TRACE_TARGET=1280x720 \
VICTORY_TRACE_FORMAT=10 VICTORY_TRACE_MAX=${TRACE_MAX:-400} \
linux/bench-scene.sh "$label" "$lines"
ls "$logs/$label" | grep -c '^trace-'
