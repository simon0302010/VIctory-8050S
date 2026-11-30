#!/usr/bin/env python3
# tr2.py <dir> <frame>: for each draw of the traced shader (VICTORY_TRACE_ONLY), before/after snapshots:
# pixels changed, bbox, value stats among changed pixels.
import sys, re, glob, numpy as np
d, frame = sys.argv[1], sys.argv[2]
lines = open(f'{d}/frame-{frame}-ops.txt', errors='replace').read().splitlines()
j = []
for l in lines:
    if re.match(r'^\d+ list ', l): j.append(l)
    elif j: j[-1] += ' ' + l
per = {}
for l in j:
    m = re.match(r'^(\d+) list (0x[0-9a-f]+) (.*)', l)
    per.setdefault(m.group(2), []).append(l)
files = {int(re.search(r'trace-\d+-(\d+)-', f).group(1)): f for f in glob.glob(f'{d}/trace-{frame}-*.raw')}
def load(f):
    b = open(f, 'rb').read(); w, h, p, fmt = np.frombuffer(b[:16], '<u4')
    return np.frombuffer(b[16:16+p*h], np.uint8).reshape(h, p)[:, :w*8].copy().view(np.float16).reshape(h, w, 4).astype(np.float32)
out = []
for lst, ls in per.items():
    for i, l in enumerate(ls):
        if 'TRACE' in l or 'b37565055f2f7d3b' not in l: continue
        tr = [int(re.search(r'TRACE (\d+)', x).group(1)) for x in ls[i+1:i+3] if 'TRACE' in x]
        if len(tr) < 2 or tr[0] not in files or tr[1] not in files: continue
        a, b = load(files[tr[0]]), load(files[tr[1]])
        ch = np.any((a != b) & ~(np.isnan(a) & np.isnan(b)), axis=2)
        n = int(ch.sum())
        mesh = re.search(r'mesh ([0-9a-f]{16})', l); mesh = mesh.group(1) if mesh else '?'
        opn = l.split()[0]
        if not n: out.append((opn, mesh, 0, '')); continue
        ys, xs = np.nonzero(ch); v = b[ch]; c = v[:, :3]
        nan = int(np.isnan(v).any(axis=1).sum()); big = int((np.abs(np.nan_to_num(c)) >= 1000).any(axis=1).sum())
        out.append((opn, mesh, n, f'bbox x{xs.min()}-{xs.max()} y{ys.min()}-{ys.max()} rgb max {np.nanmax(c):.1f} p50 {np.nanmedian(c):.3f} nan {nan} >=1000 {big} alpha {np.nanmin(v[:,3]):.2f}..{np.nanmax(v[:,3]):.2f} | before max {np.nanmax(a[ch][:, :3]):.1f}'))
for o in sorted(out, key=lambda o: int(o[0])):
    print(*o)
