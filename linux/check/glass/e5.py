#!/usr/bin/env python3
# e5.py <dir> <frame>: R32_UINT trace snapshots decoded as R9G9B9E5: texels >= 1000, max, p99.9, in seq order.
import sys, glob, re, numpy as np
d, frame = sys.argv[1], sys.argv[2]
def load(f):
    b = open(f, 'rb').read(); w, h, p, fmt = np.frombuffer(b[:16], '<u4')
    x = np.frombuffer(b[16:16+p*h], np.uint8).reshape(h, p)[:, :w*4].copy().view('<u4').reshape(h, w).astype(np.uint64)
    e = (x >> 27).astype(np.float64); s = 2.0 ** (e - 15 - 9)
    return np.stack([(x & 511) * s, ((x >> 9) & 511) * s, ((x >> 18) & 511) * s], -1), w, h
fs = sorted(glob.glob(f'{d}/trace-{frame}-*.raw'), key=lambda f: int(re.search(rf'trace-{frame}-(\d+)-', f).group(1)))
for f in fs:
    v, w, h = load(f)
    if (w, h) != (2304, 576): continue
    m = v.max(-1)
    print(re.search(r'trace-\d+-(\d+-[0-9a-f]+)', f).group(1), 'texels>=1000', int((m >= 1000).sum()), 'max', float(m.max()), 'p99.9', float(np.percentile(m, 99.9)), 'median', float(np.median(m)))
