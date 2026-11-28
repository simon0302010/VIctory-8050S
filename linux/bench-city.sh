#!/usr/bin/env bash
# The driving benchmark: the player's save from 2026-11-28 evening, copied to
# runtime/state-bench-city (never the player's own runtime/state), loaded from
# the start screen with Enter presses, then whatever BENCH_DRIVE holds (keys
# in VICTORY_KEYS syntax, appended after the Enter presses). Summary as
# bench-scene.sh's, with the single-frame (hitch) line.
#
# Usage: bench-city.sh <label> [lines]   (lines: 30 unless given)
set -u
cd "$(dirname "$0")/.."
export VICTORY_DATA_DIR=${VICTORY_DATA_DIR:-'Z:\victory\state-bench-city'}
enter=$(seq 10 5 ${BENCH_ENTER_UNTIL:-70} | sed 's/$/:Enter/' | paste -sd,)
export BENCH_KEYS=${BENCH_KEYS:-$enter${BENCH_DRIVE:+,$BENCH_DRIVE}}
exec linux/bench-scene.sh "${1:-city}" "${2:-30}"
