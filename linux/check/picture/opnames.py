import sys,re
names={}
for l in open('' + __import__('os').environ.get('NAMES','names.txt') + ''):
    h,n=l.split(None,1); names[h]=n.strip().replace('_Wrapped','')
ops=[];cur=None
for l in open(sys.argv[1],errors='replace'):
    m=re.match(r'^(\d+) list (\S+) (.*)',l)
    if m:
        if cur: ops.append(cur)
        cur=l
    elif cur is not None: cur+=l
if cur: ops.append(cur)
for o in ops:
    m=re.match(r'^(\d+) list (\S+) ([^\[|]*)\[([^\]]*)\]',o)
    if not m: print(o[:120].replace('\n',' ')); continue
    hs=re.findall(r'[0-9a-f]{16}',m.group(4))
    print(m.group(1),m.group(3).strip()[:40],' '.join(names.get(h,h)[:60] for h in hs))
