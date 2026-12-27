"""w.py KIND THREADS NAMES [RUNS] : whole clean builds, macros and build scripts too, in one process; is the program right?"""
import sys,os,subprocess,time,shutil,pathlib,re,statistics,threading
B='/scratch/dbdesign/'; kind,threads,names=sys.argv[1],sys.argv[2].split(','),sys.argv[3].split(','); runs=int(sys.argv[4]) if len(sys.argv)>4 else 1
os.chdir(os.path.expanduser('~/src/derust/oneproc/exp')); sys.argv=['x']; ns={'__name__':'x'}; exec(compile(open('world.py').read().rsplit('main()',1)[0],'w','exec'),ns)
env0={**os.environ,'DERUST_CACHE':f'{B}std/std-d-{kind}'}; C=f'{B}d-{kind}'
subprocess.run([C,'/tmp/derust/e.rs','-o','/scratch/dbdesign/tmp/e2'],env=env0,capture_output=True); subprocess.run([C,'--crate-type','proc-macro','--crate-name','pm','/tmp/derust/pm.rs','--out-dir','/tmp/derust'],env=env0,capture_output=True)
for name in names:
    old,root=f'real/base-{name}/',f'{B}world/{name}/'; full=os.path.expanduser('~/src/derust/oneproc/exp/')+old
    plan=ns['order'](ns['steps'](name)); fix=lambda t:t.replace(full,root).replace(old,root)
    text=''.join(fix('\x1f'.join([k,' '.join(map(str,n)),*w,*(f'\x1e{a}={b}' for a,b in e.items() if a!='DERUST_CACHE'),'\x1d'+e.get('CARGO_MANIFEST_DIR','')]).replace('\n',' '))+'\n' for (k,_,_,w,e),n in plan)
    os.makedirs(B+'world',exist_ok=True); f=f'{B}world/{name}.plan'; open(f,'w').write(text)
    dirs={fix(w[w.index('--out-dir')+1]) for (k,_,_,w,_),_ in plan if '--out-dir' in w}|{fix(e['OUT_DIR']) for (_,_,_,_,e),_ in plan if 'OUT_DIR' in e}
    env={**env0,'DERUST_WORLD':f,'DERUST_CACHE':env0['DERUST_CACHE']}
    for t in threads:
        walls,cpu,ok,mem,info,bad=[],[],0,0,'',''
        for _ in range(runs):
            shutil.rmtree(root,ignore_errors=True)
            for d in dirs: os.makedirs(d,exist_ok=True)
            s=time.perf_counter(); p=subprocess.Popen([C,'/tmp/derust/e.rs',f'-j{t}','--time'],env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT); T=threading.Timer(25,p.kill); T.start(); o=p.stdout.read().decode(errors='replace'); _,st,ru=os.wait4(p.pid,0); T.cancel(); p.returncode=st
            walls.append((time.perf_counter()-s)*1e3); cpu.append((ru.ru_utime+ru.ru_stime)*1e3); mem=max(mem,ru.ru_maxrss>>10); info=next((l for l in o.splitlines() if l.startswith('project:')),''); right=False
            open(f'/scratch/dbdesign/tmp/log-{name}','w').write(''.join(l+'\n' for l in o.splitlines() if l.startswith('log')))
            if st==0:
                l=[x for x in pathlib.Path(root).rglob(name) if x.is_file() and os.access(x,os.X_OK)]
                try: g=subprocess.run([l[0],'--version'],capture_output=True,timeout=10); right=g.stdout+g.stderr==open(f'{B}good/{name}','rb').read()
                except Exception as e: bad=repr(e)
            ok+=right
            if not right: open(f'/scratch/dbdesign/tmp/bad-{name}','w').write(o); bad=bad or '\n'.join([f'  exit {st}']+[l[:400] for l in o.splitlines() if re.match(r'error|thread|project: crate|  *-->|.*panicked',l)][:6])
        print(f'{name} -j{t}: {ok} of {runs} right; wall {statistics.median(walls):.0f} ms ({min(walls):.0f} to {max(walls):.0f}), cpu {statistics.median(cpu):.0f}, {mem} MB | {info[9:]}',flush=True)
        if bad: print(bad,flush=True)
