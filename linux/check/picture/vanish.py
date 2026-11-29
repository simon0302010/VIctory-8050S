# Finds local changes in still-camera stretches: blocks (24x24 of a 240x135
# downscale... here 32 px blocks of 480x270) that change a lot from one
# capture to the next while most of the picture stays.
import numpy as np, os, sys
from PIL import Image
d=sys.argv[1]; lo=int(sys.argv[2]) if len(sys.argv)>2 else 0
fs=sorted(int(f[6:-4]) for f in os.listdir(d) if f.startswith('frame-') and f.endswith('.png') and f.count('-')==1)
fs=[f for f in fs if f>=lo]
def g(n): return np.asarray(Image.open(f'{d}/frame-{n}.png').convert('L').resize((480,270))).astype(np.int16)
prev=g(fs[0]); ev=[]
for i in range(1,len(fs)):
    cur=g(fs[i]); diff=np.abs(cur-prev)
    still=np.median(diff)<3
    B=diff[:264,:].reshape(11,24,20,24).mean((1,3))
    if still:
        k=np.argwhere(B>25)
        if len(k) and len(k)<60:
            ev.append((fs[i-1],fs[i],len(k),float(B.max()),k[:4].tolist()))
    prev=cur
for e in ev: print(e)
