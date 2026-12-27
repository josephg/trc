"""bd.py A B : where two stripped programs differ"""
import sys,subprocess,collections
A,B=(open(x,'rb').read() for x in sys.argv[1:3])
def secs(f): return [(l.split()[0],int(l.split()[3],16),int(l.split()[4],16),int(l.split()[2],16)) for l in subprocess.run(f"readelf -SW {f} | grep -E 'PROGBITS|NOBITS' | sed 's/^ *\\[ *[0-9]*\\] *//'",shell=True,capture_output=True,text=True).stdout.splitlines()]
a,b=map(secs,sys.argv[1:3]); print([ (x[0],hex(x[2]),hex(y[2])) for x,y in zip(a,b) if x[2]!=y[2]] or 'sections alike')
def syms(f):
    l=[x.split(None,2) for x in subprocess.run(['nm','-n',f],capture_output=True,text=True).stdout.splitlines()]; return [(int(x[0],16),x[2]) for x in l if len(x)==3 and x[1] in 'tT']
sa,sb=syms(sys.argv[1]),syms(sys.argv[2]); d=[(x[1],x2[0]-x[0],y2[0]-y[0]) for x,x2,y,y2 in zip(sa,sa[1:],sb,sb[1:]) if x2[0]-x[0]!=y2[0]-y[0] or x[1]!=y[1]]; print(len(sa),len(sb),'fns;',len(d),'differ in size or name',d[:5])
n=[i for i,(x,y) in enumerate(zip(A,B)) if x!=y]; c=collections.Counter(); F=collections.Counter()
import bisect
T=a[0]; st=[s[0] for s in sa]
for i in n:
    s=next((s for s in a if s[1]<=i<s[1]+s[2]),None); c[s[0] if s else '?']+=1
    if s and s[0]=='.text': F[sa[bisect.bisect(st,i-s[1]+s[3])-1][1][:80]]+=1
print(len(n),'bytes',dict(c)); print(F.most_common(6)); print([ (hex(i),A[i-4:i+8].hex(),B[i-4:i+8].hex()) for i in n[:3]])
