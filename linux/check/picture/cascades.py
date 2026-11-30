import re,sys,collections,glob,os
for f in sorted(glob.glob(os.path.expanduser('~/.local/share/victory-sandbox/runtime/logs/*/frame-*-ops.txt'))):
    if os.path.getsize(f)<200000: continue
    t=open(f,errors='replace').read()
    ops=re.split(r'\n(?=\d+ list 0x)',t)
    c=collections.Counter(); cl=collections.Counter()
    for o in ops:
        if 'CLEAR' in o[:60] and '1280x5120' in o: cl['clear']+=1
        m=re.search(r'depth Some\("0x[0-9a-f]+ 1280x5120',o)
        if not m: continue
        v=re.search(r'viewport \[(\d+) (\d+) (\d+) (\d+)',o)
        c[int(v.group(2))//1280 if v else -1]+=1
    if c: print('/'.join(f.split('/')[-2:]),len(ops),'ops  per slot 0..3:',[c.get(i,0) for i in range(4)],dict(cl), 'other' if any(k not in range(4) for k in c) else '')
