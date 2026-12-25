#!/usr/bin/env python3
"""Random matches, compared with rustc: tools/patfuzz.py --cc COMPILER [-n PROGRAMS] [-s FIRST SEED] [-j JOBS] [--fns N]
A program has N functions with one `match` each over a random type. rustc says which are not exhaustive; COMPILER must say the same of
each alone. Those that are run on random values must take the same arms."""
import argparse, json, os, random, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import rustversion  # rustc of the version that we follow
A = argparse.ArgumentParser(); A.add_argument('--cc', required=True); A.add_argument('-n', type=int, default=20); A.add_argument('-s', type=int, default=1); A.add_argument('-j', type=int, default=4); A.add_argument('--fns', type=int, default=150); A.add_argument('--seed', type=int, help=argparse.SUPPRESS)
A = A.parse_args()
if A.seed is None:
    # One process for each program, so that each has a generator of its own.
    def one(s): return subprocess.run([sys.executable, __file__, '--cc', os.path.abspath(A.cc), '--fns', str(A.fns), '--seed', str(s)], capture_output=True, text=True)
    bad = 0
    with ThreadPoolExecutor(A.j) as ex:
        for r in ex.map(one, range(A.s, A.s + A.n)): bad += r.returncode != 0; print(r.stdout[:3000] + r.stderr[-2000:] if r.returncode else r.stdout.splitlines()[-1], flush=True)
    print(f'{A.n} programs, {bad} bad'); sys.exit(bad != 0)
seed, DR, N, R = A.seed, A.cc, A.fns, random.Random(A.seed)
tmp = tempfile.TemporaryDirectory(prefix='patfuzz'); os.chdir(tmp.name)
PRE='''#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn w(n: i32) { if n > 9 { w(n / 10); } unsafe { putchar(48 + n % 10); } }
#[derive(Clone, Copy)] enum O<T> { S(T), N }
#[derive(Clone, Copy)] enum E { A, B(bool), C { x: u8, y: bool } }
#[derive(Clone, Copy)] enum V {}
#[derive(Clone, Copy)] struct S<T>(T, bool);
#[derive(Clone, Copy)] struct P { a: bool, b: E }
#[derive(Clone, Copy)] enum F { A, B, C, D, G }
'''
def ty(d):
    k=R.choice(['bool','u8','i8','char','E','F','usize','V'] if d<=0 else ['bool','u8','E','F','tup','tup','arr','slice','slice','O','O','S','P','ref','str','i8','V'])
    if k=='tup': return ('tup',[ty(d-1) for _ in range(R.randint(1,3))])
    if k=='arr': return ('arr',ty(d-1),R.randint(0,3))
    if k in('slice','ref','O','S'): return (k,ty(d-1))
    return (k,)
def show(t):
    k=t[0]
    if k=='tup': return '('+''.join(show(x)+', ' for x in t[1])+')'
    if k=='arr': return f'[{show(t[1])}; {t[2]}]'
    if k=='slice': return f'&[{show(t[1])}]'
    if k=='ref': return '&'+show(t[1])
    if k in 'OS': return f'{k}<{show(t[1])}>'
    if k=='str': return '&str'
    return k
INT={'u8':[0,1,2,127,128,254,255],'i8':[-128,-127,-1,0,1,126,127],'usize':[0,1,5,100],'char':["'\\0'","'a'","'b'","'z'","'\\u{d7ff}'","'\\u{e000}'","'\\u{10ffff}'"]}
def comma(l): return ', '.join(l)
def pat(t,d=3,wild=.35):
    if R.random()<wild: return '_'
    if R.random()<.12:
        return '('+' | '.join(pat(t,d-1,.1) for _ in range(R.randint(2,3)))+')'
    k=t[0]
    if k=='bool': return R.choice(['true','false'])
    if k in INT:
        v=INT[k]; i=R.randrange(len(v)); j=R.randrange(i,len(v)); r=R.random()
        if r<.3: return str(v[i])
        if r<.6: return f'{v[i]}..={v[j]}'
        if r<.7 and i<j: return f'{v[i]}..{v[j]}'
        if r<.85: return f'({v[i]}..)'
        return f'(..={v[i]})'
    if k=='V': return '_'
    if k=='E': return [lambda:'E::A',lambda:f"E::B({pat(('bool',))})",lambda:f"E::C {{ x: {pat(('u8',))}, y: {pat(('bool',))} }}",lambda:f"E::C {{ y: {pat(('bool',))}, .. }}"][R.randrange(4)]()
    if k=='F': return 'F::'+R.choice('ABCDG')
    if k=='str': return R.choice(['""','"a"','"abcdefghijk"'])
    if k=='O': return 'O::N' if R.random()<.4 else f'O::S({pat(t[1],d-1)})'
    if k=='S': return R.choice([f"S({pat(t[1])}, {pat(('bool',))})",f"S(.., {pat(('bool',))})",f"S({pat(t[1])}, ..)"])
    if k=='P': return f"P {{ a: {pat(('bool',))}, b: {pat(('E',))} }}"
    if k=='ref': return (lambda p:('&'+p if R.random()<.5 else p) if p[0]!='&' else p)(pat(t[1],d,0.1))
    if k=='tup':
        l=[pat(x) for x in t[1]]
        if R.random()<.3 and len(l)>1: i=R.randrange(len(l)); l[i:i+R.randint(1,2)]=['..']
        return '('+comma(l)+(',)' if len(l)==1 and l[0]!='..' else ')')
    if k=='arr':
        l=[pat(t[1]) for _ in range(t[2])]
        if R.random()<.5: i=R.randint(0,len(l)); l[i:i+R.randint(0,2)]=['..']
        return '['+comma(l)+']'
    if k=='slice':
        l=[pat(t[1]) for _ in range(R.randint(0,3))]
        if R.random()<.6: l.insert(R.randint(0,len(l)),'..')
        return '['+comma(l)+']'
def val(t):
    k=t[0]
    if k=='bool': return R.choice(['true','false'])
    if k in INT: return str(R.choice(INT[k]))
    if k=='V': return None
    if k=='E': return R.choice(['E::A','E::B(true)','E::B(false)','E::C { x: 1, y: true }','E::C { x: 255, y: false }'])
    if k=='F': return 'F::'+R.choice('ABCDG')
    if k=='str': return R.choice(['""','"a"','"abcdefghijk"','"abcdefghijl"','"b"'])
    if k=='O':
        v=val(t[1])
        return 'O::N' if v is None or R.random()<.3 else f'O::S({v})'
    if k=='S':
        v=val(t[1]); return v and f'S({v}, {val(("bool",))})'
    if k=='P': return f'P {{ a: {val(("bool",))}, b: {val(("E",))} }}'
    if k=='ref': v=val(t[1]); return v and '&'+v
    if k=='tup':
        l=[val(x) for x in t[1]]; return None if None in l else '('+''.join(x+', ' for x in l)+')'
    if k in('arr','slice'):
        n=t[2] if k=='arr' else R.randint(0,4)
        l=[val(t[1]) for _ in range(n)]
        if None in l:
            if k=='arr': return None
            l=[]
        a='['+comma(l)+']'
        if k=='arr': return a
        GL.append(f'const Z{len(GL)}: {show(t)} = &{a};'); return f'Z{len(GL)-1}'
fns=[]
GL=[]
for i in range(N):
    t=ty(2); s=show(t); n=R.randint(1,7)
    arms=[pat(t,3,.08) for _ in range(n)]
    if R.random()<.15: arms=arms[:0] if t[0] in('V','tup','O') else arms
    if R.random()<.3: arms.append('_')
    g=[' if n > 5' if R.random()<.12 else '' for _ in arms]
    ref=R.random()<.2
    f=f"fn f{i}(n: i32, x: {'&' if ref else ''}{s}) -> i32 {{ match {'*' if ref and R.random()<.5 else ''}x {{ "+' '.join(f'{p}{q} => {j},' for j,(p,q) in enumerate(zip(arms,g)))+' } }'
    calls=[]
    for _ in range(6):
        v=val(t)
        if v is not None: calls.append(f"w(f{i}({R.choice([3,8])}, {'&' if ref else ''}{v}));")
    fns.append((f,calls))
L=PRE.count('\n')
def src(l,main=''): return PRE+'\n'.join(l)+'\nfn main() { '+main+' }\n'
def compile_all(F):
    p=f'a{seed}.rs'; open(p,'w').write(src([f[0] for f in F]))
    r=subprocess.run(['rustc','--edition','2021','--emit=metadata','--error-format=json','-o',f'a{seed}.rm',p],capture_output=True,text=True)
    e={}
    for l in r.stderr.splitlines():
        m=json.loads(l)
        if m.get('level')=='error' and m['spans']: 
            sp=[x for x in m['spans'] if x['is_primary']][0]; e.setdefault(sp['line_start']-L-1,(m.get('code') or {}).get('code') or m['message'])
    return e
err=compile_all(fns)
hard={i for i,c in err.items() if c not in('E0004',)}
if hard:
    fns=[f for i,f in enumerate(fns) if i not in hard]; err=compile_all(fns)
    if any(c!='E0004' for c in err.values()): print('odd',err)
bad=0; good=[]
for i,(f,c) in enumerate(fns):
    p=f'd{seed}.rs'; open(p,'w').write(src([f]))
    r=subprocess.run(f'ulimit -t 10; {DR} {p} -o d{seed}.out',shell=True,capture_output=True,text=True)
    want=i in err
    got=r.returncode!=0
    if want!=got or (got and 'non-exhaustive' not in r.stderr):
        bad+=1; print('MISMATCH rustc',err.get(i,'ok'),'| derust',r.stderr.strip()[:120]); print(f)
    elif not want: good.append((f,c))
m=' w(7); unsafe { putchar(10); } '.join(' '.join(c) for f,c in good)
p=f'g{seed}.rs'; open(p,'w').write(src([f for f,c in good]+GL,m))
r=subprocess.run(['rustc','--edition','2021','-Awarnings','-o',f'g{seed}.r',p],capture_output=True,text=True)
if r.returncode: bad+=1; print('ORACLE',r.stderr[:600])
else:
    a=subprocess.run(f'ulimit -t 10; ./g{seed}.r',shell=True,capture_output=True).stdout
    r=subprocess.run(f'ulimit -t 10; {DR} {p} -o g{seed}.d && ./g{seed}.d',shell=True,capture_output=True)
    if r.stdout!=a or r.returncode: 
        bad+=1; print('RUN DIFF',seed,r.returncode,r.stderr[:200]); 
        for k,(x,y) in enumerate(zip(a.split(b'\n'),r.stdout.split(b'\n'))):
            if x!=y: print(k,x,y,good[k]); break
print('seed',seed,'fns',len(fns),'accepted',len(good),'bad',bad)
sys.exit(bad != 0)
