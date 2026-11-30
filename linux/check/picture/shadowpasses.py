import re,sys,collections,subprocess,os,glob
L=os.path.expanduser('~/.local/share/victory-sandbox/runtime/logs/')
names={}
def name(h):
    if h in names: return names[h]
    n='?'
    for f in glob.glob(L+'shaders/'+h+'.*'):
        s=subprocess.run(['strings','-n','6',f],capture_output=True,text=True,errors='replace').stdout
        m=re.search(r'^(CS|PS|VS|MS)_\S+',s,re.M)
        if m: n=m.group(0)[:48]
    names[h]=n; return n
for fn in sys.argv[1:]:
    t=open(L+fn,errors='replace').read()
    ops=re.split(r'\n(?=\d+ list 0x)',t)
    fam=collections.Counter(); mask=collections.Counter(); drop=collections.Counter(); unnamed=0
    for o in ops:
        head=o[:300]
        m=re.search(r'\[compute ([0-9a-f]{16})\]',head)
        if 'DROP' in head:
            for h in re.findall(r'[0-9a-f]{16}',head): drop[re.sub(r'_[0-9a-f]{8}.*','',name(h))]+=1
        if not m: continue
        nm=name(m.group(1)); f=re.sub(r'_[0-9a-f]{8}.*','',nm)
        if nm=='?': unnamed+=1
        if re.search(r'hadow|Trace|Light|Mask',f): fam[f]+=1
        if '7680x90' in o: mask[f if nm!='?' else m.group(1)]+=1
    print('==',fn,len(ops),'ops; unnamed compute ops',unnamed)
    print(' shadow/light compute:',dict(fam))
    print(' ops touching a 7680x90 texture:',dict(mask))
    print(' dropped:',dict(drop.most_common(8)))
