"""ovh.py KIND THREADS DIRS [RUNS] : the same units compiled plainly as one crate, as one crate in the engine, and as many crates in the engine"""
import sys,os,subprocess,time,statistics,re
B='/scratch/dbdesign/'; kind,threads,dirs=sys.argv[1],sys.argv[2].split(','),sys.argv[3].split(','); runs=int(sys.argv[4]) if len(sys.argv)>4 else 5
C=f'{B}d-{kind}'; E={**os.environ,'DERUST_CACHE':f'{B}std/std-d-{kind}'}; subprocess.run([C,'/tmp/derust/e.rs','-o',B+'tmp/e2'],env=E,capture_output=True)
for d in dirs:
    d=f'{B}units/{d}'; outs=set()
    for t in threads:
        base=None
        for what,cmd,env,prog in (('plain, one crate',[C,'--edition=2021',d+'/one.rs','-o',d+'/plain',f'-j{t}'],{},d+'/plain'),('engine, one crate',[C,'/tmp/derust/e.rs',f'-j{t}'],{'DERUST_WORLD':d+'/plan1'},d+'/o/one'),('engine, many crates',[C,'/tmp/derust/e.rs',f'-j{t}'],{'DERUST_WORLD':d+'/plan'},d+'/o/prog')):
            w=[];mem=0
            for _ in range(runs):
                subprocess.run(['rm','-f',prog]); s=time.perf_counter(); p=subprocess.Popen(cmd,env={**E,**env},stdout=subprocess.PIPE,stderr=subprocess.STDOUT,cwd=B); o=p.stdout.read().decode(errors='replace'); _,st,ru=os.wait4(p.pid,0); p.returncode=st; w.append((time.perf_counter()-s)*1e3); mem=max(mem,ru.ru_maxrss>>10)
                if st: print(what,'exit',st,[l[:200] for l in o.splitlines() if 'error' in l or 'panicked' in l][:3]); break
            if st: continue
            q=subprocess.run(['perf','stat','-x,','-e','instructions:u,instructions:k,task-clock',*cmd],env={**E,**env},capture_output=True,text=True,cwd=B).stderr
            g=lambda e:float(next((l.split(',')[0] for l in q.splitlines() if e in l),0)); ins,ker,cpu=g('instructions:u')/1e9,g('instructions:k')/1e9,g('task-clock')
            outs.add(subprocess.run([prog],capture_output=True).stdout); m=statistics.median(w); base=base or (ins,m,cpu)
            print(f'{os.path.basename(d)} -j{t:>2} {what:20} wall {m:6.0f} ms ({m/base[1]:4.2f}x)  cpu {cpu:6.0f} ms ({cpu/base[2]:4.2f}x)  instructions {ins:6.2f} G ({ins/base[0]:4.2f}x), kernel {ker:4.2f}, {mem} MB',flush=True)
    print('same output' if len(outs)==1 else f'{len(outs)} DIFFERENT outputs')
