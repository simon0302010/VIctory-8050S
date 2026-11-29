import sys,struct,re,numpy as np
binf,opsf=sys.argv[1],sys.argv[2]
thr=float(sys.argv[3]) if len(sys.argv)>3 else 0.15
names={}
for l in open('' + __import__('os').environ.get('NAMES','names.txt') + ''):
    h,n=l.split(None,1); names[h]=n.strip().replace('_Wrapped','')
def f11(v,bits_m):
    e=(v>>bits_m)&0x1f; m=v&((1<<bits_m)-1)
    return np.where(e==0, m/(1<<bits_m)*2.0**-14, (1+m/(1<<bits_m))*2.0**(e.astype(np.float64)-15))
def decode(fmt,w,h,pitch,raw):
    rows=np.frombuffer(raw,np.uint8).reshape(h,pitch)
    if fmt==10: a=rows[:,:w*8].copy().view(np.float16).reshape(h,w,4).astype(np.float64)[...,:3]
    elif fmt==2: a=rows[:,:w*16].copy().view(np.float32).reshape(h,w,4).astype(np.float64)[...,:3]
    elif fmt==26:
        v=rows[:,:w*4].copy().view(np.uint32).reshape(h,w).astype(np.int64)
        a=np.stack([f11(v&0x7ff,6),f11((v>>11)&0x7ff,6),f11((v>>22)&0x3ff,5)],-1)
    elif fmt in(28,29,87,91): a=rows[:,:w*4].reshape(h,w,4)[...,:3]/255.0
    elif fmt==24:
        v=rows[:,:w*4].copy().view(np.uint32).reshape(h,w).astype(np.int64)
        a=np.stack([(v&1023)/1023,((v>>10)&1023)/1023,((v>>20)&1023)/1023],-1)
    elif fmt in(41,): a=rows[:,:w*4].copy().view(np.float32).reshape(h,w,1).astype(np.float64)
    elif fmt in(34,): a=rows[:,:w*4].copy().view(np.float16).reshape(h,w,2).astype(np.float64)
    elif fmt in(54,): a=rows[:,:w*2].copy().view(np.float16).reshape(h,w,1).astype(np.float64)
    else: return None
    return a
d=open(binf,'rb').read(); i=0; recs={}
while i<len(d):
    seq,res,lst=struct.unpack_from('<QQQ',d,i); x,y,w,h,p,f=struct.unpack_from('<6I',d,i+24); i+=48
    raw=d[i:i+p*h]; i+=p*h
    a=decode(f,w,h,p,raw)
    recs.setdefault((res,x,y,f),[]).append((seq,a))
# ops: seq -> op text, and the GPU order (each list's ops at its SUBMIT)
ops={}; order={}; pending={}; lastop={}
cur=None
def flush_line(l):
    pass
for l in open(opsf,errors='replace'):
    m=re.match(r'^(\d+) list (\S+) (.*)',l)
    if not m: continue
    n,lst,rest=m.groups()
    if rest.startswith('SUBMIT'):
        for L in re.findall(r'"(0x[0-9a-f]+)"',rest):
            for item in pending.pop(L,[]):
                if item[0]=='T': order[item[1]]=len(order)
        continue
    t=re.match(r'TBOX (\d+)',rest)
    if t:
        sq=int(t.group(1)); ops[sq]=lastop.get(lst); pending.setdefault(lst,[]).append(('T',sq)); continue
    m2=re.match(r'([^\[|]*)\[([^\]]*)\]',rest)
    hs=re.findall(r'[0-9a-f]{16}',m2.group(2)) if m2 else []
    lastop[lst]=n+' '+(m2.group(1).strip()[:30] if m2 else rest[:40])+' '+' '.join(names.get(h,h)[:50] for h in hs)
print('lists never submitted:',len(pending),sum(len(v) for v in pending.values()))
for k in recs: recs[k].sort(key=lambda sa: order.get(sa[0],1e9))
print('snapshots not in the listing:',sum(1 for k in recs for s_,a in recs[k] if s_ not in order))
for k,v in sorted(recs.items(), key=lambda kv: order.get(kv[1][0][0],1e9)):
    if v[0][1] is None: print('fmt',k,'undecoded'); continue
    prev=None; out=[]
    for seq,a in v:
        mval=a.mean(); mx=a.max()
        if prev is not None and (abs(mval-prev[0])>thr*max(abs(prev[0]),0.02) or (mx>4*max(prev[1],0.05))):
            out.append(f'  seq {seq}: mean {prev[0]:.3g}->{mval:.3g} max {prev[1]:.3g}->{mx:.3g}  after op {ops.get(seq,"?")}')
        prev=(mval,mx)
    print(f'res {k[0]:#x} box ({k[1]},{k[2]}) f{k[3]}: {len(v)} snaps, first seq {v[0][0]} final mean {v[-1][1].mean():.3g} max {v[-1][1].max():.3g}')
    for o in out[:25]: print(o)
