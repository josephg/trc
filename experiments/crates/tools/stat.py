# stat.py DERUST N prog:dep:env ... : min and median of --time columns, wall time and faults
import sys,subprocess,re,time,resource,os,statistics as S
D,N=sys.argv[1],int(sys.argv[2])
for j in (1,8):
  rows={c:[] for c in sys.argv[3:]}
  for i in range(N):
    for c in rows:
        p,dep,e=(c.split(':')+['',''])[:3]
        D1,p=p.split("|") if "|" in p else (D,p); a=[D1,p,'-o','/tmp/cd_out_%d'%os.getpid(),'-j',str(j),'--time']+(['--dep',dep] if dep else [])
        r0=resource.getrusage(resource.RUSAGE_CHILDREN); t=time.perf_counter()
        r=subprocess.run(a,capture_output=True,text=True,env=dict(os.environ,**({'IMG':e} if e else {})),timeout=60)
        w=(time.perf_counter()-t)*1e3; r1=resource.getrusage(resource.RUSAGE_CHILDREN)
        if r.returncode: print(c,r.stderr); sys.exit(1)
        x=dict((k,float(v)) for k,v in re.findall(r'([a-z]+) ([\d.]+)',(r.stdout+r.stderr).split('|')[0]))
        x['total']=float(re.search(r'total ([\d.]+)',r.stdout+r.stderr)[1]); x['wall']=w; x['minflt']=r1.ru_minflt-r0.ru_minflt; x['majflt']=r1.ru_majflt-r0.ru_majflt; x['sys']=(r1.ru_stime-r0.ru_stime)*1e3
        rows[c].append(x)
  for c,l in rows.items(): print(f'j{j} {c:28}',' '.join(f'{k} {min(x[k] for x in l):.2f}' for k in l[0]), '| med total %.2f'%S.median(x['total'] for x in l))
os.unlink('/tmp/cd_out_%d'%os.getpid())
