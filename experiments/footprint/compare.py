#!/usr/bin/env python3
"""v.py -n N -p P [-t SECTION] label=bin[,ENV=V].. -- files : interleaved wall time (min/med) from --time, perf counters, sha of output. Hold the lock outside."""
import sys,subprocess,re,os,hashlib,statistics as st
a=sys.argv[1:]; n=15; p=3; phases=['bodies','total']
while a[0] in('-n','-p','-s'):
    if a[0]=='-n': n=int(a[1])
    if a[0]=='-p': p=int(a[1])
    if a[0]=='-s': phases=a[1].split(',')
    a=a[2:]
i=a.index('--'); V=[]
for x in a[:i]:
    l,r=x.split('=',1); r=r.split(','); V.append((l,r[0],dict(e.split('=') for e in r[1:])))
D=os.path.join(os.environ.get('TMPDIR','/tmp'),'v%d'%os.getpid()); linux=sys.platform=='linux'
pin=['taskset','-c','2'] if linux else []
EV=[['instructions:u','cycles:u','cycles:k','branch-misses:u','ic_tag_hit_miss.instruction_cache_miss:u']]
for f in a[i+1:]:
    T={l:{} for l,_,_ in V}; C={l:{} for l,_,_ in V}; H={}; nt=1
    def run(pre,b,e,ph=True):
        r=subprocess.run(pre+pin+[b,f,'-o',D,'-j','1']+(['--time'] if ph else []),capture_output=True,text=True,env=dict(os.environ,**e))
        if r.returncode: sys.exit(b+r.stderr[:500])
        return r.stderr
    for k in range(n):
        for l,b,e in V:
            s=run([],b,e); nt=int(re.search(r'(\d+) tokens',s)[1])
            d=dict((k,float(v)) for k,v in re.findall(r'(\w+) ([\d.]+)',s.split('| ')[0]+' '+re.search(r'total [\d.]+',s)[0]))
            for q in phases: T[l].setdefault(q,[]).append(d[q])
            if l not in H: H[l]=hashlib.sha1(open(D,'rb').read()).hexdigest()[:8]
    if linux:
        for k in range(p):
            for l,b,e in V:
                for ev in EV:
                    s=run(['perf','stat','-x',';','-e',','.join(ev)],b,e,False)
                    for ln in s.splitlines():
                        c=ln.split(';')
                        if len(c)>3 and c[0].isdigit(): C[l].setdefault(c[2],[]).append(int(c[0]))
    print(os.path.basename(f),nt,'tokens; n',n,'perf',p if linux else 0)
    base=None
    for l,_,_ in V:
        o='  %-16s'%l; m=[min(T[l][q]) for q in phases]; md=[st.median(T[l][q]) for q in phases]
        if base is None: base=(m,md)
        for q,x,y,bx,by in zip(phases,m,md,*base): o+=f' {q} {x:.2f}/{y:.2f} ({(x/bx-1)*100:+.1f}/{(y/by-1)*100:+.1f}%)'
        if C[l]:
            nm=dict(zip(EV[0],['ins','cyc','kcyc','brm','l1i'])); o+=' | '+' '.join('%s %.2f'%(nm[k],st.median(v)/nt) for k,v in C[l].items())
        print(o,H[l],flush=True)
os.path.exists(D) and os.remove(D)
