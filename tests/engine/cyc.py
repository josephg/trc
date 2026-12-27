"""cyc.py KIND PLAN THREADS [N] : cycles of a plan by syscall or fault with its caller, and by own fns"""
import sys,os,subprocess,re,collections
B='/scratch/dbdesign/'; k,plan,t=sys.argv[1:4]; N=int(sys.argv[4]) if len(sys.argv)>4 else 16
env={**os.environ,'DERUST_CACHE':f'{B}std/std-d-{k}','DERUST_WORLD':plan}
subprocess.run(['perf','record','-q','-F','4999','-e','cycles','--call-graph','fp','-o',B+'tmp/pc.data',f'{B}d-{k}','/tmp/derust/e.rs',f'-j{t}'],env=env,capture_output=True)
o=subprocess.Popen(['perf','script','-i',B+'tmp/pc.data','-F','comm,ip,sym,dso'],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True).stdout
def short(s): return "::".join(re.findall(r"\d+([a-z_A-Z][a-z_A-Z0-9]*)",re.sub(r"Cs[0-9A-Za-z]+_","",s))[-2:]) if s.startswith("_R") else s[:46]
K=collections.Counter(); S=collections.Counter(); I=collections.Counter(); st=[]; n=kn=0
def done():
    global n,kn
    if not st: return
    n+=1; own=[short(s) for s,l in st if '/d-' in l]
    if 'kernel' in st[0][1]:
        kn+=1; y=next((s for s,l in reversed(st) if 'kernel' in l and s.startswith(('__x64_sys','do_user_addr','ksys','__do_sys','irq','sysvec'))),st[0][0]); K[y+' < '+' < '.join(own[:3])]+=1
    else: S[' < '.join(own[:1]) or st[0][0]]+=1
    for x in set(own): I[x]+=1
for l in o:
    if l[:1] not in ' \t\n': done(); st=[]; continue
    l=l.strip()
    if l: p=l.split(None,1); r=p[1] if len(p)>1 else ''; i=r.rfind(' ('); st.append((r[:i].split('+0x')[0],r[i:]))
done(); print(n,'samples, kernel',f'{kn/n*100:.0f}%')
for h,c in (('kernel',K),('own',S),('inclusive',I)):
    print('--',h); [print(f'{v/n*100:5.1f}% {x[:190]}') for x,v in c.most_common(N if h!='inclusive' else 2*N)]
