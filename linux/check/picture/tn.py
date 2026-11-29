import numpy as np, sys, os
from PIL import Image
d=sys.argv[1]
fs=sorted(int(f[6:-4]) for f in os.listdir(d) if f.endswith('.png') and f.count('-')==1)
N=fs[-300:]
g=lambda n: np.asarray(Image.open(f'{d}/frame-{n}.png').convert('L')).astype(np.float32)
vals=[]
a,b=g(N[0]),g(N[1])
for n in N[2:]:
    c=g(n)
    r=np.abs(b-(a+c)/2)
    still=np.abs(c-a)<8      # where the neighbours agree (no motion)
    vals.append(float((r[still]>25).mean()*100))
    a,b=b,c
v=sorted(vals); print(d, 'flicker pct median', round(v[len(v)//2],2), 'p90', round(v[int(len(v)*.9)],2))
