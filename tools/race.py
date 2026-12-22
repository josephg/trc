#!/usr/bin/env python3
"""race.py COMPILER [-s SECONDS] [-j THREADS,..] [-p PROCESSES] [-t TARGET] [-a "MORE OPTIONS"] FILES (or directories with a main.rs) : looks for output that depends on thread scheduling.
Compiles each file again and again with several threads and compares every output with that of -j 1. A rare race (one wrong
file in 1000 runs) needs thousands of runs; tools/check.sh does only a few. A run that takes over 10 s is stopped and counts as wrong.
Exit status 1 if any output differed."""
import resource,sys,subprocess,hashlib,time,tempfile,os
from concurrent.futures import ThreadPoolExecutor
a=sys.argv[1:]; o={'-s':'50','-j':'2,3,8','-p':'2','-t':'','-a':''}; f=[]
while a:
    x=a.pop(0)
    if x in o: o[x]=a.pop(0)
    else: f.append(x)
cc,files=f[0],f[1:]; d=tempfile.mkdtemp(); js=o['-j'].split(','); P=int(o['-p'])
def run(p,j,out):
    try: r=subprocess.run([cc]+(['--target',o['-t']] if o['-t'] else [])+o['-a'].split()+[p,'-o',out,'-j',j],stdout=subprocess.DEVNULL,timeout=10,preexec_fn=lambda: resource.setrlimit(resource.RLIMIT_CPU,(20,20)))
    except subprocess.TimeoutExpired: print(f'HANG: {p} -j {j}',flush=True); return 'hung'
    if r.returncode: return 'failed'
    return hashlib.sha1(open(out,'rb').read()).hexdigest()
files=[p+'/main.rs' if os.path.isdir(p) else p for p in files]
ref={p:run(p,'1',d+'/ref') for p in files}; end=time.time()+float(o['-s'])
def work(w):
    n={}; i=w
    while time.time()<end:
        p,j=files[i%len(files)],js[i//len(files)%len(js)]; i+=1; k=(p,j); r=n.setdefault(k,[0,0]); r[0]+=1; r[1]+=run(p,j,f'{d}/{w}')!=ref[p]
    return n
tot={}
with ThreadPoolExecutor(P) as ex:
    for n in ex.map(work,range(P)):
        for k,(x,y) in n.items(): t=tot.setdefault(k,[0,0]); t[0]+=x; t[1]+=y
bad=0
for (p,j),(x,y) in sorted(tot.items()): bad+=y; print(f'{p.removesuffix('/main.rs')[-40:]:40} -j {j}: {y} wrong or hung of {x}')
print('failed at -j 1: '+' '.join(p for p in files if ref[p] in ('failed','hung'))) if {'failed','hung'}&set(ref.values()) else None
sys.exit(bad>0 or bool({'failed','hung'}&set(ref.values())))
