import sys,struct,re,numpy as np
# boxchanges.py <logs dir> <frame> <x,y>: per host list, the draws after which one VICTORY_TRACE_BOX box (8-bit RGBA target) changed, with its mean RGBA and the share of black texels; names from linux/check/glass/names.txt.
d0,frame,bx=sys.argv[1],sys.argv[2],tuple(map(int,sys.argv[3].split(',')))
NAMES={}
for l in open('/home/simon/Dokumente/Rust/victory/VIctory-Belobug-AMD/linux/check/glass/names.txt'):
    p=l.split(None,1)
    if len(p)==2: NAMES[p[0]]=re.sub(r'_Wrapped$','',p[1].strip())
data=open(f'{d0}/traceboxes-{frame}.bin','rb').read(); i=0; recs={}
while i<len(data):
    seq,res,lst=struct.unpack_from('<QQQ',data,i); x,y,w,h,p,f=struct.unpack_from('<6I',data,i+24); i+=48
    if (x,y)==bx: recs[seq]=(lst,np.frombuffer(data[i:i+p*h],np.uint8).reshape(h,p)[:,:w*4].reshape(h,w,4).copy())
    i+=p*h
joined=[]
for l in open(f'{d0}/frame-{frame}-ops.txt',errors='replace'):
    if re.match(r'^\d+ list ',l): joined.append(l.rstrip('\n'))
    elif joined: joined[-1]+=' '+l.strip()
lastop={};seqop={};seqlist={}
for l in joined:
    m=re.match(r'^(\d+) list (0x[0-9a-f]+) (.*)',l)
    if not m: continue
    lst,rest=m.group(2),m.group(3)
    t=re.match(r'TBOX (\d+)',rest)
    if t: seqop[int(t.group(1))]=lastop.get(lst,''); seqlist[int(t.group(1))]=lst; continue
    if re.match(r'(draw|mesh|dispatch|indirect)',rest): lastop[lst]=(m.group(1),rest)
bylist={}
for s,(hl,a) in sorted(recs.items()): bylist.setdefault(hl,[]).append((s,a))
for hl,ss in bylist.items():
    prev=None; n=0
    for s,a in ss:
        if prev is not None and not np.array_equal(prev,a):
            op=seqop.get(s,('?',''))
            hs=re.findall(r'\b[0-9a-f]{16}\b',op[1].split('|')[0]) if op else []
            nm=','.join(NAMES.get(h,h) for h in dict.fromkeys(hs))
            print(f'list {hl:#x} seq {s} op#{op[0]} {a.reshape(-1,4).mean(0).round(1)} rgb0 {(a[...,:3].max(2)<=2).mean():.2f} | {op[1].split()[0] if op[1] else "?"} {nm[:110]} | {" ".join(hs)}')
            n+=1
        prev=a
    print(f'-- list {hl:#x}: {len(ss)} snapshots, {n} changes, first {ss[0][1].reshape(-1,4).mean(0).round(1)}, last {ss[-1][1].reshape(-1,4).mean(0).round(1)}')
