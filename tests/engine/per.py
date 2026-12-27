"""per.py COMPILER NAME JOBS RUNS : a program and the libraries below it, one process per crate as cargo would do it, with the macro crates there already"""
import sys,os,subprocess,time,statistics,resource,re,glob,shutil,threading,concurrent.futures as cf
K,N,J,RUNS=sys.argv[1:5]; src=open('/scratch/dbdesign/merge.py').read(); sys.argv=['x',N,N]; exec(src[:src.index("seen=collections")])
D=f'{B}merged/per-{K}/'; W=f'{B}world/{N}/'; shutil.rmtree(D,ignore_errors=True)
exe=[os.path.expanduser('~/.rustup/toolchains/1.101.0-x86_64-unknown-linux-gnu/bin/rustc')] if K=='rustc' else [B+'d-'+K]
for m in macros:
    d=m['out'].replace(W,D); os.makedirs(d); shutil.copy(glob.glob(f'{B}base/bl-{"rustc" if K=="rustc" else "main"}-{N}/debug/**/lib{m["name"]}-*.so',recursive=True)[0],d+f'/lib{m["name"]}{m["extra"]}.so')
jobs=[]
for x in need:
    w=[a.replace(W,D) for a in x['w']]; w=w[w.index('--crate-name'):]; w=w[:next((i for i,a in enumerate(w) if a.startswith('\x1e')),len(w))]; w=[a for a in w if not a.startswith('--json') and a!='--error-format=json']; os.makedirs(x['out'].replace(W,D),exist_ok=True)
    for e in x['ext']: 
        if find(e) in macros: i=w.index(e.replace(W,D)); w[i]=e.split('=')[0]+'='+glob.glob(find(e)['out'].replace(W,D)+'/*.so')[0]
    jobs.append((x,exe+w,{**os.environ,**x['env'],'DERUST_CACHE':f'{B}std/std-d-{K}'}))
def go():
    done={id(x):threading.Event() for x,_,_ in jobs}; bad=[]
    sem=threading.Semaphore(int(J))
    def one(x,c,e):
        for d in x['deps'].values():
            if id(d) in done: done[id(d)].wait()
        with sem: r=subprocess.run(c,env=e,cwd=x['cwd'],capture_output=True,text=True)
        if r.returncode: bad.append((x['name'],r.stderr[-600:]))
        done[id(x)].set()
    s=time.perf_counter(); T=[threading.Thread(target=one,args=j) for j in jobs]; [t.start() for t in T]; [t.join() for t in T]
    return (time.perf_counter()-s)*1e3,bad
w=[];cpu=[]
for i in range(int(RUNS)):
    a=resource.getrusage(resource.RUSAGE_CHILDREN); t,bad=go(); b=resource.getrusage(resource.RUSAGE_CHILDREN); w.append(t); cpu.append((b.ru_utime+b.ru_stime-a.ru_utime-a.ru_stime)*1e3)
    if bad: print(len(bad),'failed',bad[0]); sys.exit(1)
p=[q for q in glob.glob(main['out'].replace(W,D)+'/*') if os.access(q,os.X_OK) and not q.endswith('.d')][0]
print(f'{K} {N}, {len(jobs)} processes, {J} at once: right {subprocess.run([p,"--version"],capture_output=True).stdout==open(B+"good/"+N,"rb").read()}; wall {statistics.median(w):.0f} ms ({min(w):.0f} to {max(w):.0f}), cpu {statistics.median(cpu):.0f}')
