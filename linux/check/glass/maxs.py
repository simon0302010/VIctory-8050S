#!/usr/bin/env python3
# maxs.py <dir> <frame>: tapL (r,g,b = probe light x s38, a = s38): per frame, the largest probe light / s38
# (the texel value sampled) over all b375 draws, and the count of pixels above the source's possible max.
import re, glob, sys, numpy as np
d, frame = sys.argv[1], sys.argv[2]
exec(open('linux/check/glass/px.py').read().split('for ls in per.values():')[0].replace("d, frame, op = sys.argv[1], sys.argv[2], sys.argv[3]", ""))
allv = []
for ls in per.values():
    for i, l in enumerate(ls):
        if 'TRACE' in l or 'b37565055f2f7d3b' not in l: continue
        tr = [int(re.search(r'TRACE (\d+)', x).group(1)) for x in ls[i+1:i+3] if 'TRACE' in x]
        if len(tr) < 2: continue
        a, b = load(files[tr[0]]), load(files[tr[1]])
        ch = np.any((a != b) & ~(np.isnan(a) & np.isnan(b)), axis=2); v = b[ch]
        if len(v) and len(v) < 100000: allv.append(v)
v = np.concatenate(allv); s = v[:, 3]; t = v[:, :3].max(1) / np.where(s > 0, s, np.nan)
print('px', len(v), 's38 median', float(np.nanmedian(s)), 'texel max', float(np.nanmax(t)), 'p99.9', float(np.nanpercentile(t, 99.9)), '>4600:', int((t > 4600).sum()), '>65504 (clipped):', int((v[:, :3] >= 65504).any(1).sum()))
