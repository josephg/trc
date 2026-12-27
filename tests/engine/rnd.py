"""rnd.py KIND THREADS NAME SEED COUNT : random edits in random crates in a process that stays; after each the program is compared with that of a clean build"""
import sys,os,re,random,time
sys.argv,a=[sys.argv[0],*sys.argv[1:4],'999'],sys.argv; B='/scratch/dbdesign/'
src=open(B+'ed.py').read(); src=src.replace("B+'srcs/'",f"B+'srcs{a[4]}/'").replace("live/","live%s/"%a[4]).replace("(?<!srcs)","(?<!srcs%s)"%a[4]); exec(src[:src.index("root,f=prepare('stay')")])
root,f=prepare('stay'); seed,count=int(a[4]),int(a[5]); R=random.Random(seed); err=f'{B}tmp/rnd{seed}.err'
p=subprocess.Popen([C,'/tmp/derust/e.rs',f'-j{t}','--time'],env={**ENV,'DERUST_WORLD':f,'DERUST_STAY':'1','PROJECT_LOG':'1'},stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=open(err,'w'),text=True)
def answer():
    for l in p.stdout:
        if l.startswith('built'): _,c,ms=l.split(); return int(c),float(ms)
    return None,0
def build(): p.stdin.write('build\n'); p.stdin.flush(); return answer()
assert answer()[0]==0
# the files that libraries of the program are made from
crates=[l.split('\x1f') for l in plan.split('\n') if l.startswith('L') and 'debuginfo=2' in l]; files=[]
for c in crates:
    d=[x[1:] for x in c if x.startswith('\x1d')][0]; r=next(x for x in c if x.endswith('.rs') and not x.startswith('\x1e')); q=os.path.join(d,r)
    for w,_,l in os.walk(os.path.dirname(q)):
        if not re.search(r'/(tests|benches|examples|bin)(/|$)',w[len(d):]): files+=[os.path.join(w,x) for x in l if x.endswith('.rs')]
files=[x for x in files if x.startswith(S) and os.path.getsize(x)<400000]
FN=re.compile(r'^( *)(?:pub(?:\([a-z]+\))? )?(?:unsafe )?fn \w+[^;{}]*\{\n',re.M)
def change(text):
    m=[x for x in FN.finditer(text)]
    if not m: return None
    x=R.choice(m); e=x.end(); ind=x[1]; end=text.find('\n'+ind+'}',e-1)
    if end<0: return None
    k=R.randrange(8); body=text[e:end]
    if k==0: return 'statement',text[:e]+ind+'    let _q = 1u8;\n'+text[e:]
    if k==1: return 'blank lines above',text[:x.start()]+'\n\n'+text[x.start():]
    if k==2: return 'comment in body',text[:e]+ind+'    // more\n'+text[e:]
    if k==3: return 'panic with a line',text[:e]+ind+'    if std::hint::black_box(false) { panic!("here") }\n'+text[e:]
    if k==4: return 'new fn',text[:x.start()]+ind+'#[allow(dead_code)] fn new_fn_q() -> u32 { 5 }\n'+text[x.start():]
    if k==5: return 'type error',text[:e]+ind+'    let _q: u8 = "";\n'+text[e:]
    if k==6:
        l=[y for y in re.finditer(r'^.*;\n',body,re.M)]
        if not l: return None
        y=R.choice(l); return 'line gone',text[:e+y.start()]+text[e+y.end():]
    l=[y[1] for y in re.finditer(r'\blet (?:mut )?([a-z]\w+)\b',body)]
    if not l: return None
    n=R.choice(l); return 'renamed',text[:e]+re.sub(rf'(?<![\w.]){n}(?![\w!])',n+'_q',body)+text[end:]
bad=done=0; tiers={}; begun={}
while done<count:
    q=R.choice(files)
    try: text=open(q).read()
    except UnicodeDecodeError: continue
    if begun and R.random()<.45: q=R.choice(list(begun)); what,new='back',begun.pop(q)
    else:
        if q in begun: continue
        r=change(text)
        if r is None or r[1]==text: continue
        what,new=r; begun[q]=text
    open(q,'w').write(new); n0=os.path.getsize(err); c,ms=build(); done+=1
    log=open(err,errors='replace').read()[n0:]; k=len(re.findall(r'^log +[\d.]+ +[\d.]+ (?:front|program) ',log,re.M)); tier='bodies' if ' bodies ' in log and k==0 else 'nothing' if ' link ' not in log and k==0 else f'{k} crates'
    o=program(root); mine=digest(o) if c==0 else '-'; rc,h,_,e,cms=clean(); ok=c is not None and (c==0)==(rc==0) and mine==h
    print(f'{done:3} {what:18} {q[len(S):].split("1949cf8c6b5b557f/")[-1][:52]:52} {ms:7.1f} ms {tier:10} exit {c}/{rc} '+('ok' if ok else 'WRONG'),flush=True)
    if not ok:
        bad+=1; [subprocess.run(['objcopy','--strip-debug',str(x),f'{B}tmp/rnd{seed}.{done}.{w}']) for w,x in (('stay',o),('clean',program(f'{B}live{seed}/clean/{name}/'))) if x]; open(f'{B}tmp/rnd{seed}.{done}','w').write(log)
        for l in re.findall(r'(?:thread|error).*',log)[:3]: print('      ',l[:200])
        if c is None or bad>3: break
for q,x in begun.items(): open(q,'w').write(x)
print('wrong:',bad,'of',done)
if c is not None: p.stdin.close(); p.wait(timeout=10)
