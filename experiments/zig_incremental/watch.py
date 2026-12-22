#!/usr/bin/env python3
"""watch.py ZIG gen DIR FUNCTIONS|zig SRC_DIR [-n RUNS] [-debounce MS] [-inc 0|1] : edit-to-binary latency of `zig build --watch [-fincremental]`.
Clock: from before the edit is written until the installed program, started again and again, shows the edit in its output.
Also prints the time the build system reports for the compile step. "zig" edits the Zig compiler's own source."""
import sys,os,subprocess,time,re,threading,shutil,random
a=sys.argv[1:]; zig=os.path.abspath(a[0]); mode=a[1]; d=os.path.abspath(a[2]); a=a[3:]; N=int(a.pop(0)) if mode=='gen' else 0
o={'-n':'7','-debounce':'50','-inc':'1','-only':''}
while a: o[a[0]]=a[1]; a=a[2:]
Z=os.path.expanduser('~/src/derust/target/zig'); here=os.path.dirname(os.path.abspath(__file__)); n=int(o['-n']); out=Z+'/watch-out'; lc=Z+'/lc-watch'
for x in (out,lc): shutil.rmtree(x,ignore_errors=True)
env=dict(os.environ,ZIG_GLOBAL_CACHE_DIR=Z+'/cache',ZIG_LOCAL_CACHE_DIR=lc)
args=['--watch','--debounce',o['-debounce'],'--summary','all','--color','off','-p',out]+(['-fincremental'] if o['-inc']=='1' else [])
saved={}
def edit(f,fn):
    p=f'{d}/{f}'; s=open(p).read(); saved.setdefault(p,s); t=fn(s); assert t!=s,f
    x=time.perf_counter(); open(p,'w').write(t); return x
if mode=='gen':
    shutil.copy(here+'/build.zig',d); prog=[out+'/bin/p']; multi=os.path.exists(d+'/types.zig'); K=len([f for f in os.listdir(d) if re.fullmatch(r'm\d+\.zig',f)]) or 1
    hf='types.zig' if multi else 'main.zig'; X=N//2+1; wf=f'm{X//((N+K-1)//K)}.zig' if multi else 'main.zig'
    # each kind makes its edit and also changes the tag main prints, so that the new program can be told from the old
    tagf=lambda k:(lambda s:re.sub(r'\{d\}[^"]*\\n','{d} v%d\\\\n'%k,s)); mainf='main.zig'; want=lambda k:f'v{k}\n'
    def both(f,g,k):
        if f==mainf: return edit(f,lambda s:tagf(k)(g(s)))
        edit(f,g); return edit(mainf,tagf(k))
    kinds={'body':lambda k:edit(mainf,tagf(k)),
     'comment':lambda k:both(wf,lambda s:f'// {k}\n'+s,k),
     'type':lambda k:both(hf,lambda s:s.replace('S0 = struct { a','S0 = struct { e: i64 = 0, a') if 'e: i64 = 0' not in s else s.replace('e: i64 = 0, ',''),k)}
    kinds['sigN']=lambda k:both(hf,lambda s:s.replace('hot(v: i64, n: i64)','hot(v: i64, n: i32)') if 'hot(v: i64, n: i64)' in s else s.replace('hot(v: i64, n: i32)','hot(v: i64, n: i64)'),k)
else:
    args+=['-Dno-lib','-Dno-langref','-Dversion-string=0.18.0-dev.1936+475c4cee8']; prog=[out+'/bin/zig','version']; want=lambda k:f'v{k}\n'
    def ver(k): return edit('src/main.zig',lambda s:re.sub(r'(build_options\.version \+\+ ")[^"]*(\\n")',lambda m:m[1]+f' v{k}'+m[2],s))
    kinds={'body':ver,
     'comment':lambda k:(edit('src/Sema.zig',lambda s:f'// {k}\n'+s),ver(k))[1],
     'type':lambda k:(edit('src/Zcu.zig',lambda s:s.replace('\nzz_dummy: u32 = 0,\n','\n') if 'zz_dummy' in s else s.replace('\nsema_prog_node:','\nzz_dummy: u32 = 0,\nsema_prog_node:',1)),ver(k))[1]}
p=subprocess.Popen([zig,'build']+args,cwd=d,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,start_new_session=True)
log=[]
def rd():
    for l in p.stdout: log.append((time.perf_counter(),l.decode(errors='replace')))
threading.Thread(target=rd,daemon=True).start()
def wait(k,t0,limit=300):
    while time.perf_counter()-t0<limit:
        if p.poll() is not None: raise SystemExit('zig build exited: '+''.join(l for _,l in log[-15:]))
        try:
            r=subprocess.run(prog,capture_output=True); s=(r.stdout+r.stderr).decode(errors='replace')
        except OSError: s=''
        if s and (k is None or s.endswith(want(k))): return (time.perf_counter()-t0)*1e3,s
        time.sleep(.0005)
    raise SystemExit(f'no new program after {limit} s: '+''.join(l for _,l in log[-15:]))
def step():
    time.sleep(.3); r=[l for _,l in log if re.search(r'compile exe .* success',l)]; return r[-1].strip() if r else '?'
try:
    t,s=wait(None,time.perf_counter(),900); time.sleep(1); print(f"{mode} {os.path.basename(d)} inc={o['-inc']} debounce={o['-debounce']}: first build {t:.0f} ms; {step()}; binary {os.path.getsize(prog[0])>>10} KB",flush=True)
    k=0
    for name,f in kinds.items():
        if o['-only'] and name not in o['-only'].split(','): continue
        ts=[]; st=[]
        for i in range(n):
            k+=1; ts.append(wait(k,f(k))[0]); st.append(re.sub(r'.*success ','',step()))
        v=sorted(ts); print(f"  {name:8} edit to new program: min {v[0]:7.0f}  med {v[len(v)//2]:7.0f}  max {v[-1]:7.0f} ms n={n}; compile step: {' '.join(st)}",flush=True)
finally:
    import signal
    try: os.killpg(p.pid,signal.SIGKILL)
    except ProcessLookupError: pass
    for f,s in saved.items(): open(f,'w').write(s)
