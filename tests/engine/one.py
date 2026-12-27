"""one.py COMPILER(derust kind or rustc) NAME THREADS RUNS : the merged crate, compiled in a single pass"""
import sys,os,json,subprocess,time,statistics,re
B='/scratch/dbdesign/'; k,n,t,runs=sys.argv[1:5]; a=json.load(open(f'{B}merged/{n}/args.json')); PM=os.path.exists(f'{B}merged/{n}/src/main.rs'); O=f'{B}merged/lib{n}-{k}.so' if PM else f'{B}merged/out-{k}-{n}'
C=[os.path.expanduser('~/.cargo/bin/rustc'),'+1.101.0'] if k=='rustc' else [B+'d-'+k,f'-j{t}','--time']
c=[*C,'--crate-name',n,'--edition=2024',f'{B}merged/{n}/{"src/" if PM else ""}main.rs','--crate-type','proc-macro' if PM else 'bin','--cap-lints=allow','-Cdebuginfo=2','-o',O]
for x in a['cfg']: c+=['--cfg',x]
import glob
for m in a['macros']:
    m=m.split('=')[0]; l=[f'{B}merged/lib{m}-{k}.so'] if os.path.exists(f'{B}merged/lib{m}-{k}.so') else glob.glob(f'{B}base/bl-{"rustc" if k=="rustc" else "main"}-{n}/debug/**/lib{m}-*.so',recursive=True); assert l,m; c+=['--extern',f'{m}={l[0]}']
env={**os.environ,**a['env'],'DERUST_CACHE':f'{B}std/std-d-{k}'}; w=[];cpu=[]
for i in range(int(runs)):
    if os.path.exists(O): os.remove(O)
    s=time.perf_counter(); p=subprocess.Popen(c,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True); o=p.stdout.read(); _,st,ru=os.wait4(p.pid,0); w.append((time.perf_counter()-s)*1e3); cpu.append((ru.ru_utime+ru.ru_stime)*1e3)
if st:
    open(f'{B}tmp/one.log','w').write(o); e=re.findall(r'^error.*?(?=\n\n|\Z)',o,re.M|re.S); print('exit',st,len(e),'errors'); print('\n'.join('\n'.join(l[:170] for l in x.split('\n')[:5]) for x in e[:int(sys.argv[5]) if len(sys.argv)>5 else 14]) or o[-1500:])
elif PM: print(f'{k} {n} -j{t}: wall {statistics.median(w):.0f} ms ({min(w):.0f} to {max(w):.0f}), cpu {statistics.median(cpu):.0f}')
else:
    g=subprocess.run([O,'--version'],capture_output=True); g2=subprocess.run([O,'abc','abd','xyz'],capture_output=True)
    print(f'{k} {n} -j{t}: right {g.stdout+g.stderr==open(f"{B}good/{n}","rb").read()}, {g2.stdout[:60]}; wall {statistics.median(w):.0f} ms ({min(w):.0f} to {max(w):.0f}), cpu {statistics.median(cpu):.0f}, {os.path.getsize(O)>>10} KB'); print(next((l for l in o.splitlines() if l.startswith('read')),''))
