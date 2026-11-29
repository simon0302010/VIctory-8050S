import sys,numpy as np
sys.argv=[0,'.']
exec(open('/home/simon/.claude/jobs/9c46606a/tmp/ff.py').read().split('from numpy.lib')[0])
from numpy.lib.stride_tricks import sliding_window_view as sw
from PIL import Image
import glob
out=[]
for pat in ['frame-3000-42-*.raw','frame-3000-58-*.raw']:
    p=glob.glob(pat)[0]; w,h,fmt,rows=load(p); L=np.nan_to_num(lum(w,h,fmt,rows),posinf=1e9)
    P=np.pad(L,2,mode='edge'); med=np.median(sw(P,(5,5)).reshape(h,w,25),axis=2)
    ff=(L>1.0)&(L>20*np.maximum(med,1e-3))
    img=np.clip(L/np.percentile(L,99)*255,0,255).astype(np.uint8)
    rgb=np.stack([img]*3,-1); rgb[ff]=[255,0,255]
    Image.fromarray(rgb).resize((960,540),Image.NEAREST).save('/home/simon/.claude/jobs/9c46606a/tmp/'+pat[:13]+'.png')
