"""live.py KIND THREADS NAME EDIT TIMES [perf]: toggles one edit in a living process; times, and a profile by phase."""
import sys,os,re,subprocess,time,statistics
sys.argv,a=[sys.argv[0],*sys.argv[1:4],'999'],sys.argv; B='/scratch/dbdesign/'
src=open(B+'ed.py').read(); head=src[:src.index("root,f=prepare('stay')")]; exec(head)
root,f=prepare('stay'); k,n=int(a[4]),int(a[5])
p=subprocess.Popen([C,'/tmp/derust/e.rs',f'-j{t}','--time'],env={**ENV,'DERUST_WORLD':f,'DERUST_STAY':'1','PROJECT_LOG':'1'},stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=open('/scratch/dbdesign/tmp/live.err','w'),text=True)
def answer():
    for l in p.stdout:
        if l.startswith('built'): _,c,ms=l.split(); return int(c),float(ms)
    return None,0
def build(): p.stdin.write('build\n'); p.stdin.flush(); return answer()
rss=lambda:int(re.search(r'VmRSS:\s+(\d+)',open(f'/proc/{p.pid}/status').read())[1])>>10
answer(); m0=rss()
if os.environ.get("MEM"): p.stdin.write("memory\n"); p.stdin.flush(); time.sleep(1)
perf=None
if len(a)>6: perf=subprocess.Popen(['perf','record','-q','-F','1499','--call-graph','fp','-o','/scratch/dbdesign/tmp/p.data','-p',str(p.pid)],stderr=subprocess.DEVNULL); time.sleep(.5)
what,crate,file,old,new=EDITS[k]; path=os.path.join(find(crate),file); text=open(path).read(); assert path.startswith(S) and old in text
l=[]
try:
    for i in range(n):
        open(path,'w').write(text.replace(old,new,1) if i%2==0 else text); c,ms=build(); l.append(ms)
        if c!=0: print('exit',c); break
finally: open(path,'w').write(text)
if os.environ.get("MEM"): p.stdin.write("memory\n"); p.stdin.flush(); time.sleep(1)
if perf: subprocess.run(['pkill','-INT','-P',str(os.getpid()),'perf']); perf.wait()
print(f'{what}: median {statistics.median(l):.1f} ms, {min(l):.1f} to {max(l):.1f}; memory {m0} to {rss()} MB in {len(l)} builds'); p.stdin.close(); p.wait(timeout=10)
