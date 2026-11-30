#!/usr/bin/env python3
# ch.py <dir> <frame> <op>: per-channel stats of what the traced draw <op> wrote.
import sys, re, glob, numpy as np
d, frame, op = sys.argv[1], sys.argv[2], sys.argv[3]
lines = open(f'{d}/frame-{frame}-ops.txt', errors='replace').read().splitlines()
j = []
for l in lines:
    if re.match(r'^\d+ list ', l): j.append(l)
    elif j: j[-1] += ' ' + l
per = {}
for l in j: per.setdefault(l.split()[2], []).append(l)
files = {int(re.search(r'trace-\d+-(\d+)-', f).group(1)): f for f in glob.glob(f'{d}/trace-{frame}-*.raw')}
def load(f):
    b = open(f, 'rb').read(); w, h, p, fmt = np.frombuffer(b[:16], '<u4')
    return np.frombuffer(b[16:16+p*h], np.uint8).reshape(h, p)[:, :w*8].copy().view(np.float16).reshape(h, w, 4).astype(np.float32)
for ls in per.values():
    for i, l in enumerate(ls):
        if l.split()[0] != op: continue
        tr = [int(re.search(r'TRACE (\d+)', x).group(1)) for x in ls[i+1:i+3]]
        a, b = load(files[tr[0]]), load(files[tr[1]])
        ch = np.any((a != b) & ~(np.isnan(a) & np.isnan(b)), axis=2)
        v = b[ch]
        for c, n in enumerate('rgba'):
            x = v[:, c]; f = x[np.isfinite(x)]
            print(f'{n}: nan {int(np.isnan(x).sum())} inf {int(np.isinf(x).sum())} >=1000 {int((np.abs(f)>=1000).sum())} p50 {np.median(f):.4g} p90 {np.percentile(f,90):.4g} p99 {np.percentile(f,99):.4g} max {f.max():.4g} min {f.min():.4g}')
