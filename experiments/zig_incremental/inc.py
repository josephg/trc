#!/usr/bin/env python3
"""inc.py ZIG DIR FUNCTIONS [-n RUNS] [-c CPUS] [-soak EDITS] [-seed S] [-x 'EXTRA ARGS'] [-only KIND,..]
Times incremental updates of one long-lived `zig build-exe -fincremental --listen=-` process (the protocol `zig build --watch` speaks to
the compiler), without file watching or installation. DIR holds a program from gen.py and is edited in place, then restored.
Latency = from after the source write to the compiler's answer. After every update the program is run; its output is compared with
a clean, non-incremental build of the same source. The caller holds bench.lock."""
import sys,os,struct,subprocess,time,re,random,shutil,signal
a=sys.argv[1:]; zig,d,N=os.path.abspath(a[0]),os.path.abspath(a[1]),int(a[2]); a=a[3:]
o={'-n':'9','-c':'','-soak':'0','-seed':'1','-x':'','-only':''}
while a: o[a[0]]=a[1]; a=a[2:]
RUNS=int(o['-n']); pin=['taskset','-c',o['-c']] if o['-c'] else []; ex=o['-x'].split()
Z=os.path.expanduser('~/src/derust/target/zig'); tag=os.path.basename(d)+'-'+str(os.getpid())
env=dict(os.environ,ZIG_GLOBAL_CACHE_DIR=Z+'/cache',ZIG_LOCAL_CACHE_DIR=f'{Z}/lc-inc-{tag}')
cenv=dict(env,ZIG_LOCAL_CACHE_DIR=f'{Z}/lc-clean-{tag}')
orig={f:open(f'{d}/{f}').read() for f in os.listdir(d) if f.endswith('.zig') and f!='build.zig'}
multi='types.zig' in orig; K=len(orig)-2 if multi else 1; per=(N+K-1)//K
X=N//2+1; mf=f'm{X//per}.zig' if multi else 'main.zig'; tf='types.zig' if multi else 'main.zig'; S='t.' if multi else ''
class Srv:
    def __init__(s):
        s.err=open(f'{Z}/inc-{tag}.err','ab')
        s.p=subprocess.Popen(pin+[zig,'build-exe','main.zig','--name','p','-fincremental','--listen=-']+ex,cwd=d,env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=s.err)
    def rd(s,n):
        b=b''
        while len(b)<n:
            c=s.p.stdout.read(n-len(b))
            if not c: raise EOFError(f'compiler exited, status {s.p.wait()}; see {s.err.name}')
            b+=c
        return b
    def update(s):
        t=time.perf_counter(); s.p.stdin.write(struct.pack('<II',1,0)); s.p.stdin.flush()
        while True:
            tg,n=struct.unpack('<II',s.rd(8)); b=s.rd(n)
            if tg==2: s.bin=f"{env['ZIG_LOCAL_CACHE_DIR']}/o/{b[-16:].hex()}/p"; return (time.perf_counter()-t)*1e3,None
            if tg==1 and struct.unpack('<I',b[:4])[0]>0: return (time.perf_counter()-t)*1e3,b
    def hwm(s):
        st=open(f'/proc/{s.p.pid}/status').read(); return [int(re.search(k+r':\s+(\d+)',st)[1])//1024 for k in ('VmHWM','VmRSS')]
def run(b):
    r=subprocess.run([b],capture_output=True,timeout=60); return r.returncode,r.stderr
def size(b): s=os.stat(b); return f"{s.st_size>>10} KB ({s.st_blocks>>1} on disk)"
seen={}; bad=[]; cleant=[]
def clean(k):
    if k not in seen:
        t=time.perf_counter(); r=subprocess.run([zig,'build-exe','main.zig','--name','p','-femit-bin='+f'{Z}/clean-{tag}']+ex,cwd=d,env=cenv,capture_output=True)
        cleant.append((time.perf_counter()-t)*1e3)
        seen[k]=run(f'{Z}/clean-{tag}') if r.returncode==0 else ('compile error',r.stderr[-300:])
        if r.returncode==0: seen[k]+=(os.path.getsize(f'{Z}/clean-{tag}'),)
    return seen[k]
cur=dict(orig)
def put(f,s):
    cur[f]=s; open(f'{d}/{f}','w').write(s)
def sub(f,old,new,n=1):
    s=cur[f]; assert old in s,(f,old); put(f,s.replace(old,new,n))
def fn(i): # text span of work_i in its file
    s=cur[mf]; b=s.index(f'pub fn work_{i}('); return b,s.index('\n}\n',b)
def setbody(k,i=X,extra=''):
    b,e=fn(i); s=cur[mf]; t=re.sub(r'    total = total \^ \(p\.a \+ n[^;]*\);.*?    return total;',lambda m:f'    total = total ^ (p.a + n + {k});\n{extra}    return total;',s[b:e],flags=re.S); put(mf,s[:b]+t+s[e:])
def e_noop(k): pass
def e_body(k): setbody(k)
def e_sig1(k):
    b,e=fn(X); s=cur[mf]; t=s[b:e]; t=t.replace('n: i64)','n: i32)',1) if 'n: i64)' in t else t.replace('n: i32)','n: i64)',1); put(mf,s[:b]+t+s[e:])
def e_sigN(k):
    A,B='pub fn hot(v: i64, n: i64)','pub fn hot(v: i64, n: i32)'; sub(tf,*((A,B) if A in cur[tf] else (B,A)))
def e_type(k):
    A,B='pub const S0 = struct { a: i64,','pub const S0 = struct { e: i64 = 0, a: i64,'; sub(tf,*((A,B) if A in cur[tf] else (B,A)))
def e_comment(k): put(mf,f'// shift {k}\n'+cur[mf])
def e_addfn(k):
    setbody(k,extra=f'    total = total ^ new_{k}(n);\n'); put(mf,cur[mf]+f'pub fn new_{k}(x: i64) i64 {{\n    var y: i64 = x;\n    while (y < 9) {{\n        y = y + {k};\n    }}\n    return y;\n}}\n')
kinds=dict(noop=e_noop,body=e_body,sig1=e_sig1,sigN=e_sigN,type=e_type,comment=e_comment,addfn=e_addfn)
def check(sv,what,k=None):
    r=run(sv.bin); c=clean(hash(tuple(sorted(cur.items()))))
    if r!=c[:2]: bad.append(what); print('  MISMATCH after',what,'incremental',r[0],r[1][-200:],'clean',c[0],c[1][-100:],flush=True)
    return c
def line(n,v):
    f0=v[0]; v=sorted(v); print(f"  {n:9} first {f0:8.1f}  min {v[0]:8.1f}  med {v[len(v)//2]:8.1f}  max {v[-1]:8.1f} ms  n={len(v)}",flush=True)
try:
    sv=Srv(); t,err=sv.update(); assert not err,err[-500:]
    print(f"{tag} cpus={o['-c'] or 'all'} {ex}: first incremental build {t:.0f} ms, peak/rss MB {sv.hwm()}, binary {size(sv.bin)}",flush=True)
    c=check(sv,'first build'); print(f"  clean non-incremental: {cleant[0]:.0f} ms (one run, unpinned), binary {c[2]>>10} KB")
    if int(o['-soak']):
        r=random.Random(int(o['-seed'])); ts=[]; ks=['body','sig1','sigN','type','comment','addfn']; big=0
        for i in range(int(o['-soak'])):
            k=r.choice(ks); kinds[k](i+1)
            if r.random()<.3: # also make one body longer, to force the linker to move it
                big+=1; setbody(i+1,extra=''.join(f'    total = total ^ (x + {j});\n' for j in range(big*20)))
            t,err=sv.update(); ts.append(t); assert not err,(k,err[-400:]); check(sv,f'edit {i} {k}')
            if i%20==19: print(f"  after {i+1} edits: binary {size(sv.bin)}, clean {list(seen.values())[-1][2]>>10} KB, peak/rss MB {sv.hwm()}",flush=True)
        line('soak',ts)
    else:
        for name,f in kinds.items():
            if o['-only'] and name not in o['-only'].split(','): continue
            ts=[]
            for i in range(RUNS):
                f(i+1); t,err=sv.update(); assert not err,(name,err[-400:]); ts.append(t)
                if i in (0,1,RUNS-1): check(sv,f'{name} {i}')
            line(name,ts)
            for g,s in orig.items():
                if cur[g]!=s: put(g,s)
            t,err=sv.update(); check(sv,name+' undone')
        print(f"  end: binary {size(sv.bin)}, peak/rss MB {sv.hwm()}")
    print('  mismatches:',len(bad))
finally:
    sv.p.kill()
    for g,s in orig.items(): open(f'{d}/{g}','w').write(s)
    for x in (env['ZIG_LOCAL_CACHE_DIR'],cenv['ZIG_LOCAL_CACHE_DIR']): shutil.rmtree(x,ignore_errors=True)
    for x in ('clean-'+tag,'clean-'+tag+'.o'):
        if os.path.exists(f'{Z}/{x}'): os.remove(f'{Z}/{x}')
