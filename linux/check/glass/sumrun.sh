#!/bin/bash
# sumrun.sh <dir> <frames...>: per frame: glass draws, NaN px total, >=1000 px total in small draws (<5000 px)
d=$1; shift
for f in "$@"; do python3 linux/check/glass/tr2.py $d $f 2>/dev/null | awk '$3>0' > /tmp/claude-1000/p.txt
 awk -v f=$f '{n++; for(i=1;i<=NF;i++){ if($i=="nan") nan+=$(i+1); if($i==">=1000" && $3<5000) big+=$(i+1)}} END {printf "%s: %d draws, NaN px %d, huge px (small objects) %d\n", f, n, nan, big}' /tmp/claude-1000/p.txt; done
