#!/usr/bin/env python3
"""cold.py DIR.. [-n RUNS] [-nollvm] : whole builds, interleaved: Zig self-hosted (all cores, one core, incremental mode, warm cache), LLVM, core.
Every Zig run except "warm" starts from an empty local cache but a filled global one (std already parsed). Caller holds bench.lock."""
import sys,os,subprocess,time,shutil,re
Z=os.path.expanduser('~/src/derust/target/zig'); B=os.path.expanduser('~/src/derust/target/builds'); a=sys.argv[1:]; n=7
llvm='-nollvm' not in a; a=[x for x in a if x!='-nollvm']
if '-n' in a: i=a.index('-n'); n=int(a[i+1]); del a[i:i+2]
big=lambda d: '18000' in d
M,R=Z+'/master/zig',Z+'/rel/zig'; T=Z+'/cold-out'; os.makedirs(T,exist_ok=True)
zc=lambda z,*x:[z,'build-exe','main.zig','--name','p','-femit-bin='+T+'/p',*x]
C1=['taskset','-c','2']; C8=['taskset','-c','0-7']; core=B+'/b2e0b12f96b8/core/target/release/derust'; pgo=B+'/b2e0b12f96b8-pgo-e5b17f8f/derust-pgo'
runs={'zig master, all cores':zc(M),'zig master, 8 cores':C8+zc(M,'-j8'),'zig master, 1 core':C1+zc(M,'-j1'),'zig master -fnew-linker, all cores':zc(M,'-fnew-linker'),'zig master -fnew-linker, 1 core':C1+zc(M,'-fnew-linker','-j1'),'zig master -fincremental, all cores':zc(M,'-fincremental'),
 'zig master -fincremental, 1 core':C1+zc(M,'-fincremental','-j1'),'zig master -fstrip, all cores':zc(M,'-fstrip'),'zig master check only (-fno-emit-bin), 1 core':C1+[x for x in zc(M,'-fno-emit-bin','-j1') if not x.startswith('-femit')],
 'zig 0.17.1, all cores':zc(R),'zig 0.17.1 -fincremental':zc(R,'-fincremental'),'zig master LLVM Debug, all cores':zc(M,'-fllvm'),'zig master LLVM ReleaseFast':zc(M,'-fllvm','-OReleaseFast'),
 'core plain -j1':C1+[core,'p.rs','-o',T+'/r','-j','1'],'core PGO -j1':C1+[pgo,'p.rs','-o',T+'/r','-j','1'],'core PGO -j8':C8+[pgo,'p.rs','-o',T+'/r','-j','8']}
for d in a:
    print('==',os.path.basename(d)); v={}; mem={}; t0=time.time()
    for r in range(n):
        for k,c in runs.items():
            if 'LLVM' in k and not llvm or 'LLVM' in k and r>=(1 if big(d) else 3): continue
            env=dict(os.environ,ZIG_GLOBAL_CACHE_DIR=Z+'/cache',ZIG_LOCAL_CACHE_DIR=Z+'/lc-cold'); shutil.rmtree(Z+'/lc-cold',ignore_errors=True)
            t=time.perf_counter(); p=subprocess.Popen(c,cwd=d,env=env,stdout=subprocess.DEVNULL,stderr=subprocess.PIPE); e=p.stderr.read(); _,st,ru=os.wait4(p.pid,0); t=(time.perf_counter()-t)*1e3
            if st: 
                if k not in mem: print('  FAILED',k,st,e[-200:].decode(errors='replace').replace('\n',' | '))
                mem[k]=0; continue
            v.setdefault(k,[]).append(t); mem[k]=ru.ru_maxrss>>10
    for k,t in v.items():
        t.sort(); f=T+('/r' if 'core ' in k[:5] else '/p'); print(f"  {k:46} min {t[0]:9.1f}  med {t[len(t)//2]:9.1f} ms  n={len(t)}  peak {mem[k]} MB")
