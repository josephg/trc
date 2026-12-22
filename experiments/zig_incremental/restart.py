#!/usr/bin/env python3
"""restart.py ZIG DIR.. [-n RUNS] : `zig build` as a new process each time, same cache: unchanged source, then one edited constant,
with and without -fincremental. Shows what survives process exit. Caller holds bench.lock."""
import sys,os,subprocess,time,shutil
a=sys.argv[1:]; n=5
if '-n' in a: i=a.index('-n'); n=int(a[i+1]); del a[i:i+2]
zig=os.path.abspath(a[0]); Z=os.path.expanduser('~/src/derust/target/zig'); here=os.path.dirname(os.path.abspath(__file__))
for d in a[1:]:
    shutil.copy(here+'/build.zig',d); m=d+'/main.zig'; src=open(m).read()
    for inc in ([],['-fincremental']):
        lc=Z+'/lc-restart'; shutil.rmtree(lc,ignore_errors=True); env=dict(os.environ,ZIG_GLOBAL_CACHE_DIR=Z+'/cache',ZIG_LOCAL_CACHE_DIR=lc)
        def go():
            t=time.perf_counter(); r=subprocess.run([zig,'build','-p',Z+'/restart-out']+inc,cwd=d,env=env,capture_output=True); t=(time.perf_counter()-t)*1e3
            assert r.returncode==0,r.stderr[-400:]; return t
        try:
            first=go(); same=sorted(go() for _ in range(n)); ed=[]
            for i in range(n):
                open(m,'w').write(src.replace('{d}','{d} e%d'%i)); ed.append(go())
                o=subprocess.run([Z+'/restart-out/bin/p'],capture_output=True).stderr.decode(); assert o.endswith(f'e{i}\n'),o
            ed.sort(); du=subprocess.run(['du','-sm',lc],capture_output=True,text=True).stdout.split()[0]
            print(f"{os.path.basename(d):10} {'-fincremental' if inc else 'default':14} first {first:.0f}  unchanged min {same[0]:.0f} med {same[n//2]:.0f}  edited min {ed[0]:.0f} med {ed[n//2]:.0f} ms  n={n}  cache {du} MB",flush=True)
        finally: open(m,'w').write(src)
