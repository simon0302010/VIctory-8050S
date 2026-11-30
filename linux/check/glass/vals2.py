#!/usr/bin/env python3
# vals2.py <dir> <frame>: tapX (r=s81, g=v36, b=v37, a=s82): per draw, s81/s82 histogram and NaN/huge spec sums.
import re, glob, sys, collections, numpy as np
d, frame = sys.argv[1], sys.argv[2]
exec(open('linux/check/glass/px.py').read().split('for ls in per.values():')[0].replace("d, frame, op = sys.argv[1], sys.argv[2], sys.argv[3]", ""))
for ls in per.values():
    for i, l in enumerate(ls):
        if 'TRACE' in l or 'b37565055f2f7d3b' not in l: continue
        tr = [int(re.search(r'TRACE (\d+)', x).group(1)) for x in ls[i+1:i+3] if 'TRACE' in x]
        if len(tr) < 2: continue
        a, b = load(files[tr[0]]), load(files[tr[1]])
        ch = np.any((a != b) & ~(np.isnan(a) & np.isnan(b)), axis=2); v = b[ch]
        if not len(v): continue
        bad = np.isnan(v[:, 1:3]).any(1) | (np.abs(v[:, 1:3]) >= 1000).any(1)
        print(l.split()[0], len(v), 'px; s81,s82 all:', collections.Counter(map(tuple, v[:, [0, 3]].tolist())).most_common(4),
              '| bad', int(bad.sum()), 's81,s82 there:', collections.Counter(map(tuple, v[bad][:, [0, 3]].tolist())).most_common(4))
