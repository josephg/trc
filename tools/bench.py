#!/usr/bin/env python3
"""bench.py [-n RUNS] [-j THREADS,..] [-c CPUS] [-m 1] compiler[,compiler..] file...  : per-phase minimum over runs (ms).
-c pins to a taskset CPU list; on Linux the default is CPU 2 for -j 1 and 0-7 up to -j 8. -m 1 adds phase medians. Then: median, quartiles, max, ns per token.
With several compilers: the difference of the medians of `total` to the first. Each compiler is one layout of its code, so below 5% that proves nothing (tools/stats.py).
All compile with the real library. Old ones, which had one of their own, are told to; one that knows no `--std` takes what it has, and that is said."""
import subprocess,sys,re,os,tempfile,shutil,time,random
PAUSE=.03 # s before each run: with all cores busy the clock falls, and who starts at once pays for the run before (docs/EXPERIMENTS.md, "The clock")
a=sys.argv[1:]; n=15; js=['1','8']; cpus=None; meds=False
os.environ.setdefault('DERUST_CACHE',os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)),'../target/std')))
while a and a[0].startswith('-'):
    if a[0]=='-n': n=int(a[1])
    if a[0]=='-j': js=a[1].split(',')
    if a[0]=='-c': cpus=a[1]
    if a[0]=='-m': meds=a[1]=='1'
    a=a[2:]
def label(c): # the last telling part of the path, and the kind of build: binaries of tools/pgo.sh are called *-pgo
    kind='pgo' if c.endswith('-pgo') else 'plain'
    l=([p for p in c.split('/') if p not in ('core','baseline','target','release','derust','derust-pgo')] or [c])[-1]
    return l if kind in l else f'{l} ({kind})'
out=os.path.join(tempfile.gettempdir(),'bench_out')
def with_library(c):
    """Options for the library, if the compiler knows them. Its images are made here, before anything is timed."""
    empty=out+'.rs'
    with open(empty,'w') as f: f.write('fn main() {}\n')
    done=subprocess.run([c,'--std','real',empty,'-o',out],capture_output=True,text=True)
    if done.returncode==0: return ['--std','real']
    if '--std' not in done.stderr: sys.exit(f'{label(c)}: does not compile an empty program: {done.stderr[:300]}')
    print(f'{label(c)}: does not know `--std real`, takes its own library')
    return []
options={c:with_library(c) for c in a[0].split(',')}
for f in a[1:]:
    print(os.path.basename(f))
    for j in js:
        acc={}; pin=cpus or (shutil.which('taskset') and ('2' if j=='1' else '0-7' if int(j)<9 else None)); pre=['taskset','-c',pin] if pin else []
        for r in range(n):            # interleave compilers so that noise hits all of them
            l=a[0].split(',')
            for c in random.sample(l,len(l)):
                time.sleep(PAUSE); e=subprocess.run(pre+[c,*options[c],f,'-o',out,'-j',j,'--time'],capture_output=True,text=True,timeout=20)
                if e.returncode: sys.exit(c+': '+e.stderr[:300])
                d=dict((k,float(v)) for k,v in re.findall(r'(\w+) ([\d.]+)',e.stderr.split('| ')[0]+' '+re.search(r'total [\d.]+',e.stderr)[0]))
                m=acc.setdefault(c,[{},e.stderr]); 
                for k,v in d.items(): m[0].setdefault(k,[]).append(v)
        for c in a[0].split(','):
            m,err=acc[c]
            lines=int(re.search(r'(\d+) lines',err)[1]); t=sorted(m['total'])
            code=re.search(r'code (\d+)',err)
            print(f"  -j{j:2} "+'  '.join(f"{k} {min(v):.2f}" for k,v in m.items())+f"  med {t[len(t)//2]:.2f} q {t[len(t)//4]:.2f}-{t[len(t)*3//4]:.2f} max {t[-1]:.2f} | {min(t)*1e6/int(re.search(r'(\d+) tokens',err)[1]):.2f} ns/tok {lines/min(t)/1e3:.1f} Ml/s code {int(code[1])//1024 if code else '?'}K  {label(c)}")
            first=sorted(acc[a[0].split(',')[0]][0]['total']); change=100*t[len(t)//2]/first[len(first)//2]-100
            if c!=a[0].split(',')[0]: print(f'      total to the first: {change:+.1f} %'+('' if abs(change)>=5 else ' (one layout each, unresolved)'))
            if meds: print('   median '+'  '.join(f"{k} {sorted(v)[len(v)//2]:.2f}" for k,v in m.items()))
