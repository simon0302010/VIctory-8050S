#!/usr/bin/env python3
"""What slept, and on what, in a catch-stalls dump.
Usage: stall-waits.py <ring.data.NNN> [min gap s, default 0.6]
Prints non-idle CPU samples per 250 ms (the quiet stretch is the freeze), the
longest sleeps with the kernel stack they went to sleep on, and every thread
of ours seen in reclaim, compaction or the GPU driver's allocation."""
import re, sys, collections, subprocess
gap = float(sys.argv[2]) if len(sys.argv) > 2 else 0.6
txt = subprocess.run(['perf', 'script', '-i', sys.argv[1], '-F', 'comm,tid,time,event,ip,sym'],
                     capture_output=True, text=True, errors='replace').stdout
H = re.compile(r'\s*(.+?)\s+(\d+)\s+(\d+\.\d+):\s+([\w-]+):')
ev = []; cur = None
for l in txt.splitlines():
    m = H.match(l)
    if m: cur = [m.group(1), int(m.group(2)), float(m.group(3)), m.group(4), []]; ev.append(cur)
    elif cur is not None and l.strip():
        p = l.split(None, 1); cur[4].append(p[1].strip() if len(p) > 1 else p[0])
t0 = min(e[2] for e in ev); t1 = max(e[2] for e in ev)
bins = collections.Counter(int((e[2] - t0) / 0.25) for e in ev if e[3] == 'cpu-clock' and e[0] != 'swapper')
print('dump spans %.1f s; non-idle CPU samples per 250 ms:' % (t1 - t0), ' '.join(str(bins.get(i, 0)) for i in range(int((t1 - t0) / 0.25) + 1)))
name = lambda c: re.sub(r'[-_ ]?\d+$', '', c)
bytid = collections.defaultdict(list)
for e in ev: bytid[e[1]].append(e)
agg = collections.defaultdict(list)
for tid, es in bytid.items():
    if tid == 0: continue
    for a, b in zip(es, es[1:]):
        if b[2] - a[2] > gap and a[3].startswith('context'):
            st = [s for s in a[4] if not re.match(r'(__)?(schedule|sched|preempt|perf|__perf|ctx_sched|prepare_task)', s)]
            agg[(name(a[0]), ' < '.join(st[:12]))].append((round(b[2] - a[2], 2), round(a[2] - t0, 1)))
print('longest sleeps:')
for (c, st), v in sorted(agg.items(), key=lambda x: -max(x[1])[0])[:25]:
    print('  %-16s n=%d longest %.1f s from +%.1f | %s' % (c[:16], len(v), max(v)[0], max(v)[1], st[:400]))
K = re.compile(r'compact|migrate_pages|shrink_|try_to_free_pages|alloc_pages_slowpath|swap_write|zswap|ttm_|amdgpu|drm_ioctl')
c = collections.Counter(); ex = {}
for e in ev:
    if e[1] and any(K.search(s) for s in e[4]):
        k = (name(e[0]), e[3]); c[k] += 1
        if k not in ex or len(e[4]) > len(ex[k][1]): ex[k] = (e[2] - t0, e[4])
print('threads in reclaim / compaction / the GPU driver:')
for k, n in c.most_common(12):
    print('  %-16s %-16s %5d | at +%.1f: %s' % (k[0][:16], k[1], n, ex[k][0], ' < '.join(ex[k][1][:40])[:900]))
