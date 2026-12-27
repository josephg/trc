"""ed.py KIND THREADS NAME [N..] : edits in a process that stays, each compared with a clean build of the same sources.
Sources are copies in /scratch/dbdesign/srcs. With numbers only these edits."""
import sys,os,re,subprocess,time,shutil,pathlib,hashlib
B='/scratch/dbdesign/'; kind,t,name=sys.argv[1:4]; only=[int(x) for x in sys.argv[4:]]
plan=open(f'{B}world/{name}.plan').read(); H=os.path.expanduser('~'); S=B+'srcs/'
# every package directory of the plan is copied
dirs=sorted({d for l in plan.split('\n') for d in re.findall(r'\x1d([^\x1f\n]+)',l) if d.startswith((H,'/scratch/src'))})
def place(d): return S+d.strip('/').replace('home/seph/','')
for d in dirs:
    if not os.path.isdir(place(d)): os.makedirs(os.path.dirname(place(d)),exist_ok=True); shutil.copytree(d,place(d),symlinks=True,ignore=shutil.ignore_patterns('target','.git'))
for d in sorted(dirs,key=len,reverse=True): plan=plan.replace(d,place(d))
ENV={**os.environ,'DERUST_CACHE':f'{B}std/std-d-{kind}'}; C=f'{B}d-{kind}'
def prepare(tag):
    root=f'{B}live/{tag}/{name}/'; p=plan.replace(f'{B}world/{name}/',root); shutil.rmtree(root,ignore_errors=True)
    for d in set(re.findall(r'--out-dir\x1f([^\x1f\n]*)',p))|set(re.findall(r'\x1eOUT_DIR=([^\x1f\n]*)',p)): os.makedirs(d,exist_ok=True)
    f=f'{B}live/{tag}-{name}.plan'; open(f,'w').write(p); return root,f
def program(root):
    l=[x for x in pathlib.Path(root).rglob(name) if x.is_file() and os.access(x,os.X_OK)]; return l[0] if l else None
def digest(p):
    # all but the lines, which have the paths of generated files in them, and what says where they are
    if p is None: return 'none'
    o=f'/scratch/dbdesign/tmp/strip{os.getpid()}'; subprocess.run(['objcopy','--strip-debug',str(p),o],check=True); return hashlib.sha256(open(o,'rb').read()).hexdigest()[:12]
def clean():
    root,f=prepare('clean'); s=time.perf_counter(); r=subprocess.run([C,'/tmp/derust/e.rs',f'-j{t}'],env={**ENV,'DERUST_WORLD':f},capture_output=True,text=True,timeout=60)
    p=program(root); out=subprocess.run([p,'--version'],capture_output=True,timeout=10).stdout if r.returncode==0 and p else b''
    err=sorted(set(re.findall(r'error[^"\\\n]*',r.stderr))); return r.returncode,digest(p) if r.returncode==0 else '-',out,err,(time.perf_counter()-s)*1e3
assert dirs and not any(re.search('(?<!srcs)'+re.escape(d)+'(?![-\\w.])',plan) for d in dirs), 'the plan still names the originals'
def find(crate): 
    l=[place(d) for d in dirs if re.fullmatch(re.escape(crate)+r'(-\d.*)?',os.path.basename(d))]; assert l,crate; return l[0]
exec(open(f'{B}edits_{name}.py').read())  # EDITS: list of (what, crate, file, old, new)
root,f=prepare('stay')
p=subprocess.Popen([C,'/tmp/derust/e.rs',f'-j{t}','--time'],env={**ENV,'DERUST_WORLD':f,'DERUST_STAY':'1','PROJECT_LOG':'1'},stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=(open('/scratch/dbdesign/tmp/stay.err','w').close(),open('/scratch/dbdesign/tmp/stay.err','a'))[1],text=True)
def answer():
    for l in p.stdout:
        if l.startswith('built'): _,c,ms=l.split(); return int(c),float(ms)
    return None,0
s=time.perf_counter(); c,_=answer(); print(f'first build: exit {c}, {(time.perf_counter()-s)*1e3:.0f} ms',flush=True)
def build(): p.stdin.write('build\n'); p.stdin.flush(); return answer()
c,ms=build(); print(f'nothing changed: exit {c}, {ms:.1f} ms')
bad=0
for k,(what,crate,file,old,new) in enumerate(EDITS):
    if only and k not in only: continue
    path=os.path.join(find(crate),file); text=open(path).read(); assert path.startswith(S) and text.count(old)>=1,(path,old)
    for step,to in (('there',text.replace(old,new,1)),('back',text)):
        open(path,'w').write(to); open('/scratch/dbdesign/tmp/stay.err','a').write(f'### {k} {step}\n'); c,ms=build()
        q=program(root); mine=digest(q) if c==0 else '-'; out=subprocess.run([q,'--version'],capture_output=True,timeout=10).stdout if c==0 and q else b''
        if c is None: print(k,what,step,'THE PROCESS IS GONE'); open(path,'w').write(text); sys.exit(1)
        rc,h,o,err,cms=clean(); same=(c==0)==(rc==0) and out==o; bits=mine==h
        if not same: bad+=1
        if c==0 and rc==0 and not bits:
            for w,x in (('stay',q),('clean',program(B+'live/clean/'+name+'/'))): subprocess.run(['objcopy','--strip-debug',str(x),f'/scratch/dbdesign/tmp/x{k}{step}.{w}'])
        rss=int(re.search(r'VmRSS:\s+(\d+)',open(f'/proc/{p.pid}/status').read())[1])>>10
        print(f'{k} {what:46} {step:5} {ms:7.1f} ms (clean {cms:5.0f}), exit {c}, '+('ok' if same else 'WRONG')+(', same bytes' if bits else ', other bytes')+f', {rss} MB'+(f'  {err[0][:70]}' if err else ''),flush=True)
p.stdin.close(); p.wait(timeout=10); print('wrong:',bad)
