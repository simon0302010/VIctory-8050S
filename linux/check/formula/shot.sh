#!/usr/bin/env bash
# shot.sh <label> <offsets>: screenshots only at world+offsets; prints the frame files.
cd /home/simon/Dokumente/Rust/victory/VIctory-Belobug-AMD
R=~/.local/share/victory-sandbox/runtime/logs; d=shot-$1-$(date +%s); mkdir -p $R/$d; offs=$2
VICTORY_SHADER_KEY=source VICTORY_CAPTURE_WORLD=1 VICTORY_CAPTURE_WORLD_ALSO=$offs VICTORY_CAPTURE="Z:\\victory\\logs\\$d" timeout 900 linux/bench-scene.sh $1 20 >/dev/null 2>&1
L=$R/$(cat $R/latest.txt); w=$(sed 's/\x1b\[[0-9;]*m//g' $L | grep -m1 "first frame of 500" | grep -o "frame=[0-9]*" | cut -d= -f2)
echo -n "$d world=$w log=$(cat $R/latest.txt) frames:"; for o in ${offs//,/ }; do echo -n " $R/$d/frame-$((w+o)).png"; done; echo
