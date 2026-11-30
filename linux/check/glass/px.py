#!/usr/bin/env python3
# px.py <dir> <frame> <op>: per pixel the draw wrote: r,g,b,a (after snapshot).
import sys, re, glob, numpy as np, collections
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
        nan = np.isnan(v[:, 2])
        print('alpha (latched light index) among NaN pixels:', collections.Counter(v[nan, 3].tolist()).most_common(12))
        print('alpha among finite pixels:', collections.Counter(v[~nan, 3].tolist()).most_common(12))
