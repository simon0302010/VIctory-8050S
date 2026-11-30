import re,glob,numpy as np,collections,sys
d,frame=sys.argv[1],sys.argv[2]
exec(open('linux/check/glass/px.py').read().split('for ls in per.values():')[0].replace("d, frame, op = sys.argv[1], sys.argv[2], sys.argv[3]",""))
for ls in per.values():
    for i,l in enumerate(ls):
        if 'TRACE' in l or 'b37565055f2f7d3b' not in l: continue
        tr=[int(re.search(r'TRACE (\d+)',x).group(1)) for x in ls[i+1:i+3] if 'TRACE' in x]
        if len(tr)<2: continue
        a,b=load(files[tr[0]]),load(files[tr[1]])
        ch=np.any((a!=b)&~(np.isnan(a)&np.isnan(b)),axis=2); v=b[ch]
        if not len(v): continue
        nan=np.isnan(v[:,:3]).any(1)
        if nan.any(): print(l.split()[0], 'NaN px', int(nan.sum()), 'max idx there:', collections.Counter(v[nan,3].tolist()).most_common(4), 'ok px idx:', collections.Counter(v[~nan,3].tolist()).most_common(4))
