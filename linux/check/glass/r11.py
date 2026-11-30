#!/usr/bin/env python3
# r11.py <dir> <frame>: R11G11B10 trace snapshots of a frame in seq order: count of texels >= 1000 / inf / NaN, max.
import sys, glob, re, numpy as np
d, frame = sys.argv[1], sys.argv[2]
def small(bits, m):  # unsigned small float, 5-bit exponent, m-bit mantissa
    e = (bits >> m) & 31; f = bits & ((1 << m) - 1)
    v = np.where(e == 0, f / (1 << m) * 2.0 ** -14, (1 + f / (1 << m)) * 2.0 ** (e.astype(np.float64) - 15))
    v = np.where((e == 31) & (f == 0), np.inf, v); return np.where((e == 31) & (f != 0), np.nan, v)
def load(f):
    b = open(f, 'rb').read(); w, h, p, fmt = np.frombuffer(b[:16], '<u4')
    x = np.frombuffer(b[16:16+p*h], np.uint8).reshape(h, p)[:, :w*4].copy().view('<u4').reshape(h, w)
    return np.stack([small(x & 0x7FF, 6), small((x >> 11) & 0x7FF, 6), small(x >> 22, 5)], -1)
fs = sorted(glob.glob(f'{d}/trace-{frame}-*.raw'), key=lambda f: int(re.search(rf'trace-{frame}-(\d+)-', f).group(1)))
for f in fs:
    v = load(f); fin = np.isfinite(v)
    print(re.search(r'trace-\d+-(\d+-[0-9a-f]+)', f).group(1), 'huge', int((v[fin] >= 1000).sum()), 'inf', int(np.isinf(v).sum()), 'nan', int(np.isnan(v).sum()), 'max', float(v[fin].max()), 'p99.9', float(np.percentile(v[fin], 99.9)))
