import re,sys,collections,statistics as st
def t(l):
    h,m,s=l[11:19].split(':');return int(h)*3600+int(m)*60+int(s)
fr=[];vr=[];tr=collections.Counter();full=collections.Counter()
for l in open('d2.log',errors='replace'):
    if 'INFO victory_gpu::host: ' in l and ' fps, ' in l:
        m=re.search(r' ([0-9.]+) ms/frame',l); fr.append((t(l),float(m.group(1))))
    elif 'video memory as the system counts it, with the memory line' in l:
        m=re.search(r"card's own: budget (\d+) MB, in use (\d+) MB",l); vr.append((t(l),int(m.group(2))/int(m.group(1))))
    elif 'shader translated' in l: tr[t(l)//5]+=1
    elif 'although the card has no room' in l: full[t(l)//5]+=1
def vat(x):
    b=None
    for tt,v in vr:
        if tt<=x+5: b=v
    return b
rows=[]
for tt,ms in fr:
    v=vat(tt)
    if v is None: continue
    n=sum(tr[k] for k in (tt//5-1,tt//5))
    rows.append((tt,ms,v,n))
rows=rows[20:]
for name,f in [('vram<90 trans<=2',lambda r:r[2]<.9 and r[3]<=2),('vram<90 trans>2',lambda r:r[2]<.9 and r[3]>2),('vram>=90 trans<=2',lambda r:r[2]>=.9 and r[3]<=2),('vram>=90 trans>2',lambda r:r[2]>=.9 and r[3]>2)]:
    s=[r[1] for r in rows if f(r)]
    if s: print(name,len(s),'median',round(st.median(s),1),'p90',round(sorted(s)[int(len(s)*.9)],1))
print()
good=[r[0] for r in rows if r[2]<.88 and r[1]<50][:3]
bad=[r[0] for r in rows if r[2]>=.93 and r[1]>70][:3]
keys=["the card's clock per frame","preparing per frame, the submitting thread","texture refreshes per frame, all threads","textures picked by index, the queue","host copies in the card's memory:","single frames"]
lines=[l for l in open('d2.log',errors='replace')]
for lab,ts in (('GOOD',good),('BAD',bad)):
  for x in ts[:2]:
    print('==',lab,x)
    for l in lines:
        if l[11:13].isdigit() and abs(t(l)-x)<=2 and any(k in l for k in keys) or (l[11:13].isdigit() and abs(t(l)-x)<=2 and ' fps, ' in l and 'host:' in l):
            print('  ',l[60:560].rstrip())
