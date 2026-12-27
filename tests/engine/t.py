"""t.py KIND THREADS NAMES [RUNS] [args..] : programs of real trees as projects, one after the other; time, memory, is it right?"""
import sys,os,re,subprocess,time,resource,statistics
B='/scratch/dbdesign/'; kind,threads,names=sys.argv[1],sys.argv[2].split(','),sys.argv[3].split(','); runs=int(sys.argv[4]) if len(sys.argv)>4 else 1; more=sys.argv[5:]
ns={'__name__':'x'}; os.chdir(os.path.expanduser('~/src/derust/oneproc/exp')); sys.argv=['x']
exec(compile(open(B+'reads/plan.py').read().rsplit('main()',1)[0],'p','exec'),ns)
env0={**os.environ,'DERUST_CACHE':f'{B}std/std-d-{kind}'}; C=f'{B}d-{kind}'
subprocess.run([C,'/tmp/derust/e.rs','-o','/scratch/dbdesign/tmp/e2'],env=env0,capture_output=True); subprocess.run([C,'--crate-type','proc-macro','--crate-name','pm','/tmp/derust/pm.rs','--out-dir','/tmp/derust'],env=env0,capture_output=True)
subprocess.run(['sync'])
for name in names:
    all_=ns['calls'](f'real/base-{name}.log'); libs={c.key:c for c in all_ if c.lib}; c=[c for c in all_ if c.name==name and not c.lib][-1]
    tree=f'{B}trees/{name}'; os.makedirs(B+'trees',exist_ok=True); open(tree,'w').write(''.join(map(ns['line'],ns['tree'](c,libs))))
    out=f'{B}direct/{name}'; os.makedirs(out,exist_ok=True); args=list(c.args); args[args.index('--out-dir')+1]=out; args=[x for x in args if not x.startswith('--json') and x!='--error-format=json']
    for t in threads:
        walls,ok,cpu,mem,info,bad=[],0,[],0,'',''
        for _ in range(runs):
            subprocess.run(['rm','-f',f'{out}/{name}']); s=time.perf_counter()
            p=subprocess.Popen([C,*args,f'-j{t}','--time',*more],env={**env0,**c.env,'DERUST_TREE':tree},cwd=c.env['CARGO_MANIFEST_DIR'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT)
            import threading; timer=threading.Timer(25,p.kill); timer.start(); o=p.stdout.read().decode(errors='replace'); _,st,ru=os.wait4(p.pid,0); timer.cancel(); p.returncode=st
            walls.append((time.perf_counter()-s)*1e3); cpu.append((ru.ru_utime+ru.ru_stime)*1e3); mem=max(mem,ru.ru_maxrss>>10)
            info=next((l for l in o.splitlines() if l.startswith('project:')),''); right=False
            if st==0:
                try: g=subprocess.run([f'{out}/{name}','--version'],capture_output=True,timeout=10); right=g.stdout+g.stderr==open(f'{B}good/{name}','rb').read()
                except Exception as e: bad=str(e)
            ok+=right; open(f"/scratch/dbdesign/tmp/log-{name}","w").write("".join(l+chr(10) for l in o.splitlines() if l.startswith("log")))
            if not right: bad='\n'.join([f'  exit {st}']+[l[:300] for l in o.splitlines() if re.match(r'error|thread|project: crate|  *-->|.*panicked',l)][:6]); open(f'/scratch/dbdesign/tmp/bad-{name}','w').write(o)
        print(f'{name} -j{t}: {ok} of {runs} right; wall {statistics.median(walls):.0f} ms ({min(walls):.0f} to {max(walls):.0f}), cpu {statistics.median(cpu):.0f}, {mem} MB | {info[9:]}',flush=True)
        if bad: print(bad,flush=True)
