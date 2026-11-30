#!/usr/bin/env python3
# flagdec.py <dir> <frame> <ch0> <ch1> <ch2> <ch3>: decodes a flags.py tap: per register, pixels
# flagged (over all b375 draws of the frame), and the draws with any flag.
import re, sys, collections, numpy as np
d, frame = sys.argv[1], sys.argv[2]; chans = [[r for r in c.split(',') if r] for c in sys.argv[3:7]]
exec(open('linux/check/glass/px.py').read().split('for ls in per.values():')[0].replace("d, frame, op = sys.argv[1], sys.argv[2], sys.argv[3]", ""))
cnt = collections.Counter(); combos = collections.Counter(); written = 0
for ls in per.values():
    for i, l in enumerate(ls):
        if 'TRACE' in l or 'b37565055f2f7d3b' not in l: continue
        tr = [int(re.search(r'TRACE (\d+)', x).group(1)) for x in ls[i+1:i+3] if 'TRACE' in x]
        if len(tr) < 2: continue
        a, b = load(files[tr[0]]), load(files[tr[1]])
        ch = np.any((a != b) & ~(np.isnan(a) & np.isnan(b)), axis=2); v = b[ch]
        if not len(v) or len(v) > 200000: continue
        written += len(v)
        bad = v[np.any(v != 0, axis=1)]
        names = []
        for px in bad:
            key = []
            for k, regs in enumerate(chans):
                x = int(px[[0, 1, 2, 3][k]]) if np.isfinite(px[k]) else -1
                if x < 0: key.append(f'ch{k}?{px[k]}'); continue
                for j, r in enumerate(regs):
                    if x >> (len(regs) - 1 - j) & 1: cnt[r] += 1; key.append(r)
            combos[' '.join(key)] += 1
        if len(bad): print(l.split()[0], len(v), 'px written,', len(bad), 'flagged')
print('pixels written by glass draws:', written)
print('per register:', cnt.most_common())
print('combinations:', combos.most_common(10))
