import sys,glob,re,os
d=sys.argv[1]; same=diff=0; ex=[]
for f in sorted(glob.glob(f"{d}/frame-*-buf-0aa7934094794dbf-u-1a*-f12.bin")):
    c=f.replace(".bin","-cpu.bin")
    if not os.path.exists(c): continue
    a,b=open(f,'rb').read(),open(c,'rb').read()
    if a==b: same+=1
    else:
        diff+=1; n=sum(1 for i in range(0,len(a),2) if a[i:i+2]!=b[i:i+2]); ex.append((re.search(r'frame-(\d+)',f).group(1), n))
print(f"host copy == title memory: {same}; differs: {diff}; (frame, halves differing) {ex[:12]}")
