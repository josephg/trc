#!/usr/bin/env python3
"""bench.py [-n RUNS] [-j THREADS,..] compiler[,compiler..] file...  : per-phase minimum over runs (ms)."""
import subprocess,sys,re,os,tempfile
a=sys.argv[1:]; n=15; js=['1','8']
while a and a[0].startswith('-'):
    if a[0]=='-n': n=int(a[1])
    if a[0]=='-j': js=a[1].split(',')
    a=a[2:]
out=os.path.join(tempfile.gettempdir(),'bench.out')
for f in a[1:]:
    print(os.path.basename(f))
    for j in js:
        acc={}
        for r in range(n):            # interleave compilers so that noise hits all of them
            for c in a[0].split(','):
                e=subprocess.run([c,f,'-o',out,'-j',j,'--time'],capture_output=True,text=True)
                if e.returncode: sys.exit(c+': '+e.stderr[:300])
                d=dict((k,float(v)) for k,v in re.findall(r'(\w+) ([\d.]+)',e.stderr.split('| ')[0]+' '+re.search(r'total [\d.]+',e.stderr)[0]))
                m=acc.setdefault(c,[{},e.stderr]); 
                for k,v in d.items(): m[0].setdefault(k,[]).append(v)
        for c,(m,err) in acc.items():
            lines=int(re.search(r'(\d+) lines',err)[1]); t=sorted(m['total'])
            code=re.search(r'code (\d+)',err)
            print(f"  -j{j:2} "+'  '.join(f"{k} {min(v):.2f}" for k,v in m.items())+f"  med {t[len(t)//2]:.2f} | {lines/min(t)/1e3:.1f} Ml/s code {int(code[1])//1024 if code else '?'}K  {c.split('/')[-4] if c.count('/')>3 else c}")
