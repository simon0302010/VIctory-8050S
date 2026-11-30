#!/usr/bin/env python3
# chans.py <dir> <frame> [names]: per b375 draw, per channel of the tap: NaN px, |x|>=1000 px, max finite.
import re, glob, sys, numpy as np
d, frame = sys.argv[1], sys.argv[2]; names = (sys.argv[3] if len(sys.argv) > 3 else 'r,g,b,a').split(',')
exec(open('linux/check/glass/px.py').read().split('for ls in per.values():')[0].replace("d, frame, op = sys.argv[1], sys.argv[2], sys.argv[3]", ""))
tot = np.zeros((4, 2), int)
for ls in per.values():
    for i, l in enumerate(ls):
        if 'TRACE' in l or 'b37565055f2f7d3b' not in l: continue
        tr = [int(re.search(r'TRACE (\d+)', x).group(1)) for x in ls[i+1:i+3] if 'TRACE' in x]
        if len(tr) < 2: continue
        a, b = load(files[tr[0]]), load(files[tr[1]])
        ch = np.any((a != b) & ~(np.isnan(a) & np.isnan(b)), axis=2); v = b[ch]
        if not len(v) or len(v) > 100000: continue
        out = []
        for k in range(4):
            x = v[:, k]; n = int(np.isnan(x).sum()); h = int((np.abs(x[~np.isnan(x)]) >= 1000).sum())
            tot[k] += (n, h)
            if n or h: out.append(f'{names[k]} nan {n} huge {h} max {np.nanmax(np.abs(x)):.3g}')
        if out: print(l.split()[0], len(v), 'px:', '; '.join(out))
print('total', {names[k]: tuple(tot[k]) for k in range(4)})
