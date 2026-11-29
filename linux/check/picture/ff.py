import sys,os,struct,numpy as np
d=sys.argv[1]
def load(p):
    b=open(p,'rb').read(); w,h,pitch,fmt=struct.unpack('<4I',b[:16]); rows=np.frombuffer(b[16:],np.uint8)
    rows=rows[:pitch*h].reshape(h,pitch) if len(rows)>=pitch*h else None
    return w,h,fmt,rows
def f11(x,man):
    e=(x>>man)&31; m=(x&((1<<man)-1)).astype(np.float32)
    v=np.where(e==0, m/(1<<man)*2.0**-14, (1+m/(1<<man))*2.0**(e.astype(np.float32)-15))
    return np.where(e==31, np.inf, v)
def lum(w,h,fmt,rows):
    if fmt==10: a=rows[:, :w*8].view(np.float16).reshape(h,w,4).astype(np.float32); return a[...,0]*.2126+a[...,1]*.7152+a[...,2]*.0722
    if fmt==2: a=rows[:, :w*16].view(np.float32).reshape(h,w,4); return a[...,0]*.2126+a[...,1]*.7152+a[...,2]*.0722
    if fmt in (26,42):
        u=rows[:, :w*4].view(np.uint32).reshape(h,w)
        r=f11(u&0x7ff,6); g=f11((u>>11)&0x7ff,6); bb=f11(u>>22,5)
        return r*.2126+g*.7152+bb*.0722
    if fmt==54: return rows[:, :w*2].view(np.float16).reshape(h,w).astype(np.float32)
    if fmt==41: return rows[:, :w*4].view(np.float32).reshape(h,w)
    return None
from numpy.lib.stride_tricks import sliding_window_view as sw
for f in sorted([x for x in os.listdir(d) if x.endswith('.raw')], key=lambda s:int(s.split('-')[2])):
    if not f.endswith('.raw'): continue
    w,h,fmt,rows=load(os.path.join(d,f))
    if rows is None or w<16 or h<16: continue
    L=lum(w,h,fmt,rows)
    if L is None: continue
    L=np.nan_to_num(L,nan=0,posinf=1e9)
    P=np.pad(L,2,mode='edge'); med=np.median(sw(P,(5,5)).reshape(h,w,25),axis=2)
    ff=(L>1.0)&(L>20*np.maximum(med,1e-3))
    n=int(ff.sum())
    if n or fmt in (10,26):
        ys,xs=np.nonzero(ff)
        top=sorted(zip(L[ff],xs,ys),reverse=True)[:3]
        print(f"{f[11:60]:50s} fmt={fmt} max={L.max():.3g} p99.9={np.percentile(L,99.9):.3g} fireflies={n} top={[(round(float(v),1),int(x),int(y)) for v,x,y in top]}")
