#!/usr/bin/env python3
"""sym.py counts.txt binary out.json : resolves every counted address to its inline chain [(func, file:line)...], innermost first."""
import sys,subprocess,json,re
cnt,exe,out=sys.argv[1:4]
A=[];L=[]
for l in open(cnt).read().splitlines()[1:]:
    a,n,e=l.split()
    if a[0]=='L': L.append((int(a[1:],16),int(n)))
    else: A.append((int(a,16),int(n),int(e)))
open(out+'.addr','w').write('\n'.join(hex(0x100000000+a) for a,_,_ in A))
o=subprocess.run(['atos','-o',exe,'-l','0x100000000','-i','-f',out+'.addr'],capture_output=True,text=True).stdout
bl=o.rstrip('\n').split('\n\n'); assert len(bl)==len(A),(len(bl),len(A))
dis=subprocess.run(['otool','-tvV',exe],capture_output=True,text=True).stdout; op={}
for l in dis.splitlines():
    m=re.match(r'^([0-9a-f]{16})\t(\S+)\t?(.*)',l)
    if m: op[int(m[1],16)-0x100000000]=(m[2],m[3])
R=[]
for (a,n,e),b in zip(A,bl):
    ch=[]
    for x in b.split('\n'):
        m=re.match(r'^(.*?) \(in [^)]*\)(?: \(([^)]*)\))?',x); ch.append((m[1] if m else x,(m[2] or '') if m else ''))
    R.append((a,n,e,op.get(a,('?',''))[0],op.get(a,('?',''))[1],ch))
json.dump(dict(main=R,lib=L),open(out,'w'))
