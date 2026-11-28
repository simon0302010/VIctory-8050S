import sys,glob,re,struct
d=sys.argv[1]; rows={}
for f in glob.glob(f"{d}/frame-*-buf-0aa7934094794dbf-u-1a*-f12.bin"):
    fr=int(re.search(r'frame-(\d+)-',f).group(1)); b=open(f,'rb').read()
    rows[fr]=(re.search(r'-u-(\w+)-f12',f).group(1), b)
fr=sorted(rows); stale=moved=0
for k in fr:
    if k-3 in rows and k-1 in rows and rows[k][0]==rows[k-3][0]:
        if rows[k][1]==rows[k-3][1] and rows[k-1][1]!=rows[k-3][1]: stale+=1
        elif rows[k][1]!=rows[k-3][1]: moved+=1
print(f"{d.split('/')[-1]}: frames {len(fr)}, buffer same as 3 frames before while the frame between moved: {stale}; updated: {moved}")
