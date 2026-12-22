#!/usr/bin/env python3
"""scale.py [-n RUNS] [-j 1,2,4,6,8] [-o SAVE.json] compiler(prof build) file
Interleaves thread counts. For each phase prints wall, busy time, clock, instructions, cycles, system time, wait."""
import subprocess,sys,json,os,tempfile,statistics as st
a=sys.argv[1:]; n=9; js=[1,2,4,6,8]; save=None
while a[0].startswith('-'):
    if a[0]=='-n': n=int(a[1])
    if a[0]=='-j': js=[int(x) for x in a[1].split(',')]
    if a[0]=='-o': save=a[1]
    a=a[2:]
out=os.path.join(tempfile.mkdtemp(),'o'); runs={j:[] for j in js}
la0=os.getloadavg()
for r in range(n):
    for j in js:
        e=subprocess.run([a[0],a[1],'-o',out,'-j',str(j)],capture_output=True,text=True,env={**os.environ,'PROF':'1'}).stderr
        ev=[l.split()[1:] for l in e.splitlines() if l.startswith('EV ')]
        ev=[[x[0]]+[int(v) for v in x[1:]] for x in ev]
        runs[j].append(ev)
la1=os.getloadavg()
def regions(ev):
    """serial intervals and parallel regions in order: name -> dict"""
    R={}; mains=[x for x in ev if x[1]==-1]; pars=[x for x in ev if x[1]!=-1]
    for m in mains:
        nm,_,t0,t1,ip,ie,cp,ce,us,sy,te=m
        ps=[p for p in pars if p[2]>=t0 and p[3]<=t1]
        nw=max([p[1] for p in ps],default=0)+1
        d=R.setdefault(nm,dict(wall=0,ins=0,cyc=0,busy=0,sys=0,te=0,ce=0,ie=0,wait=0,start=0,pre=0,par=0))
        d['wall']+=(t1-t0)/1e6
        if nw>1:
            d['par']=nw
            for p in ps:
                d['ins']+=p[4]+p[5]; d['ie']+=p[5]; d['cyc']+=p[6]; d['ce']+=p[7]; d['busy']+=(p[8]+p[9])/1e6; d['sys']+=p[9]/1e6; d['te']+=p[10]/1e6
                d['pre']+=((p[3]-p[2])-(p[8]+p[9]))/1e6     # descheduled or blocked inside the region
                d['start']+=(p[2]-t0)/1e6; d['wait']+=(t1-p[3])/1e6
        else:
            d['ins']+=ip+ie; d['ie']+=ie; d['cyc']+=cp; d['ce']+=ce; d['busy']+=(us+sy)/1e6; d['sys']+=sy/1e6; d['te']+=te/1e6; d['pre']+=((t1-t0)-(us+sy))/1e6
    return R
res={}
for j in js:
    rs=[regions(e) for e in runs[j]]; tot=[sum(d['wall'] for d in r.values()) for r in rs]
    names=list(rs[0]); med={k:{f:st.median(r[k][f] for r in rs) for f in rs[0][k]} for k in names}
    mn={k:min(r[k]['wall'] for r in rs) for k in names}
    res[j]=dict(tot=tot,med=med,min=mn)
    print(f"\n-j {j}: total min {min(tot):.2f} med {st.median(tot):.2f}  runs {n}  load {la0[0]:.1f}->{la1[0]:.1f}")
    print(f"{'phase':10} {'min':>7} {'med':>7} | {'busy':>7} {'sys':>6} {'start':>6} {'wait':>6} {'presmp':>6} | {'Mins':>7} {'Mcyc':>7} {'IPC':>5} {'GHz':>5} | {'E-time':>6}")
    for k in names:
        d=med[k]; 
        if mn[k]<0.05: continue
        tp=d['busy']-d['te']
        print(f"{k:10} {mn[k]:7.2f} {d['wall']:7.2f} | {d['busy']:7.2f} {d['sys']:6.2f} {d['start']:6.2f} {d['wait']:6.2f} {d['pre']:6.2f} | {d['ins']/1e6:7.1f} {(d['cyc']+d['ce'])/1e6:7.1f} {d['ins']/(d['cyc']+d['ce']+1):5.2f} {d["cyc"]/1e6/max(tp,.001):5.2f} | {d['te']:6.2f}")
if save: json.dump(res,open(save,'w'))
