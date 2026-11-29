import numpy as np, os, sys
from PIL import Image
d=sys.argv[1]
fs=sorted(int(f[6:-4]) for f in os.listdir(d) if f.endswith('.png') and f.count('-')==1)
fs=[f for f in fs if f>1200]
g=lambda n: np.asarray(Image.open(f'{d}/frame-{n}.png').convert('RGB').resize((240,135))).astype(np.int16)
a,b=g(fs[0]),g(fs[1]); out=[]
for i in range(2,len(fs)):
    c=g(fs[i])
    la,lb,lc=a.mean(2),b.mean(2),c.mean(2)
    ch=(np.abs(lb-la)>50)&(np.abs(lc-la)<20)
    out.append((int(ch.sum()),fs[i-1])); a,b=b,c
out.sort(reverse=True); print(d,out[:6])
