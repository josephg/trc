#!/usr/bin/env python3
# tools/latefuzz.py DERUST [-j JOBS] [-s FIRST_SEED] [-n PROGRAMS]: programs in which only a later statement shows what a
# reference refers to (a `str`, a slice, something thin), compared with rustc. Programs that rustc rejects do not count.
import argparse, collections, concurrent.futures, os, random, resource, subprocess, sys, tempfile
HEAD='''use std::mem::{size_of_val, align_of_val};
extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: usize) { if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn show(n: usize) { num(n); unsafe { putchar(32); } }
#[derive(Clone, Copy)] struct G<T> { a: u8, t: T, b: u16 }
#[derive(Clone, Copy)] struct P<A, B>(A, B);
#[derive(Clone, Copy)] enum En<T> { No, One(T), Two { k: u8, v: T } }
static T0: [u64; 4] = [1; 4];
fn id<T>(t: T) -> T { t }
fn pair<T: Copy>(t: T) -> (T, u8, T) { (t, 3, t) }
fn wrap<T>(t: T) -> Option<T> { Some(t) }
impl<T: Copy> G<T> { fn get(&self) -> T { self.t } fn by(self, k: u8) -> (u8, T) { (k, self.t) } }
fn sel<T>(a: T, b: T, c: bool) -> T { if c { a } else { b } }
'''
PTR=['&T0[..1 + 2]','&[[1u8; 3], [2; 3]][..]','"abc"','"hello"','&[1u16, 2, 3][..]','&[1u32, 2][..]','&[(1u8, 2u32); 3][..]','&7u64','&(1u8, 2u16)','&[1u16; 5]','&&5u8','&"pq"']
def prog(r):
    cnt=[0]
    def v():
        cnt[0]+=1; return 'v%d'%cnt[0]
    # use: statements that look at reference expression e (of type &_)
    def use(e,d=0):
        k=r.randrange(15)
        if d>2: k=0
        x=v()
        if k==0: return f'show(size_of_val({e})); show(align_of_val({e}));'
        if k==1: return f'let {x} = {e}; '+use(x,d+1)
        if k==2: return f'let {x}: &_ = {e}; '+use(x,d+1)
        if k==3: return f'let {x} = ({e}, 1u8); '+use(x+'.0',d+1)
        if k==4: return f'let {x} = [{e}, {e}]; '+use(f'{x}[{r.randrange(2)}]',d+1)
        if k==5: return f'let {x} = G {{ a: 1, t: {e}, b: 2 }}; show({x}.a as usize); '+use(x+'.t',d+1)
        if k==6: return f'let {x} = id({e}); '+use(x,d+1)
        if k==7: return f'let {x} = pair({e}); show({x}.1 as usize); '+use(f'{x}.{r.choice("02")}',d+1)
        if k==8: return f'if let Some({x}) = wrap({e}) {{ '+use(x,d+1)+' }'
        if k==9: return f'let {x} = &{e}; '+use('*'+x if r.random()<.5 else x,d+1).replace('**','**')
        if k==10: return f'let {x} = &raw const *{e}; let {x} = unsafe {{ &*{x} }}; '+use(x,d+1)
        if k==11: return f'let {x} = G {{ a: 1, t: {e}, b: 2 }}; let {x} = {x}.{r.choice(["get()","by(2).1"])}; '+use(x,d+1)
        if k==12: return f'let {x} = || {e}; let {x} = {x}(); '+use(x,d+1)
        if k==13: return f'let mut {x} = {e}; let {x}r = &mut {x}; *{x}r = {e}; '+use(x,d+1)
        return f'let {x} = sel({e}, {e}, {r.choice(["true","false"])}); '+use(x,d+1)
    # shape: (type-with-hole value builder, pattern binding)
    def shape(d=0):
        k=r.randrange(9)
        if d>1: k=0
        if k==0: x=v(); return (lambda e:e),x,[x]
        f,p,b=shape(d+1)
        if k==1: return (lambda e:f'({f(e)}, 9u8)'),f'({p}, _)',b
        if k==2: return (lambda e:f'(4u8, {f(e)})'),f'(_, {p})',b
        if k==3: return (lambda e:f'G {{ a: 1, t: {f(e)}, b: 5 }}'),f'G {{ t: {p}, .. }}',b
        if k==4:
            g,q,c=shape(d+1); return (lambda e:f'P({f(e)}, {g(e)})'),f'P({p}, {q})',b+c
        if k==5: return (lambda e:f'[{f(e)}, {f(e)}]'),f'[_, {p}]',b
        if k==6: return (lambda e:f'({f(e)},)'),f'({p},)',b
        if k==7: return (lambda e:f'P(1u32, {f(e)})'),f'P(_, {p})',b
        return (lambda e:f'({f(e)}, {f(e)}, 1u16)'),f'({p}, _, _)',b
    def block():
        e=r.choice(PTR); f,p,b=shape(); u=' '.join(use(x) for x in b); o=v(); i=v(); k=r.randrange(8)
        if k==0: return f'let mut {o} = None; let mut {i} = 0; while {i} < 2 {{ if let Some({p}) = {o} {{ {u} }} {o} = Some({f(e)}); {i} += 1; }}'
        if k==1: return f'let mut {o} = None; let mut {i} = 0; while {i} < 3 {{ match {o} {{ None => show(0), Some({p}) => {{ {u} }} }} {o} = Some({f(e)}); {i} += 1; }}'
        if k==2: return f'let {o} = |{o}: &_| {{ {use(o)} }}; {o}({e});'
        if k==3: x=v(); return f'let {o} = |{x}: (&_, u8)| {{ {use(x+".0")} show({x}.1 as usize); }}; {o}(({e}, 6));'
        if k==4: x=v(); return f'let {x}: (u8, &_); let {i} = 1; if {i} == 1 {{ {x} = (1, {e}); }} else {{ {x} = (2, {e}); }} {use(x+".1")}'
        if k==5: return f'let mut {o} = En::No; let mut {i} = 0; while {i} < 3 {{ match {o} {{ En::No => show(0), En::One({p}) | En::Two {{ v: {p}, .. }} => {{ {u} }} }} {o} = if {i} == 0 {{ En::One({f(e)}) }} else {{ En::Two {{ k: 1, v: {f(e)} }} }}; {i} += 1; }}'
        if k==6: x=v(); return f'let mut {o} = [None, None]; let mut {i} = 0; while {i} < 2 {{ let {x} = {o}; if let Some({p}) = {x}[1] {{ {u} }} {o}[1] = Some({f(e)}); {o}[0] = {o}[1]; {i} += 1; }}'
        x=v(); y=v(); return f'let {y} = {i_(i)}; let {o} = |{x}| {{ let {y}: &_ = {x}; {use(y)} show({y}n); }}; {o}({e});'.replace(y+'n','1').replace(f'let {y} = {i_(i)}; ','',1)
    def i_(i): return '0'
    fs=[]
    for j in range(4): fs.append(f'fn f{j}{r.choice(["","","<T>"])}() {{ {block()} }}')
    return HEAD+'\n'.join(fs)+'\nfn main() { '+' '.join(f'f{j}{"::<u8>" if f"fn f{j}<T>" in fs[j] else ""}();' for j in range(4))+' }\n'
def run(cmd, t):
    try: p = subprocess.run(cmd, capture_output=True, timeout=t, preexec_fn=lambda: resource.setrlimit(resource.RLIMIT_CPU, (20, 20)))
    except subprocess.TimeoutExpired: return 'timeout', b'', b''
    return p.returncode, p.stdout, p.stderr
def one(derust, tmp, seed):
    b = os.path.join(tmp, str(seed))
    try:
        with open(b + '.rs', 'w') as f: f.write(prog(random.Random(seed)))
        if run(['rustc', '--edition', '2021', '-A', 'warnings', b + '.rs', '-o', b + '.r'], 60)[0] != 0: return seed, 'invalid', ''
        c, _, e = run([derust, b + '.rs', '-o', b + '.d'], 10)
        if c != 0: return seed, 'rejected', e.decode(errors='replace').split('\n')[0]
        x, y = run([b + '.r'], 10)[:2], run([b + '.d'], 10)[:2]
        return seed, 'same' if x == y else 'DIFFERENT', '' if x == y else f'{x} {y}'
    finally:
        for e in ('.rs', '.r', '.d'):
            if os.path.exists(b + e): os.remove(b + e)
def main():
    a = argparse.ArgumentParser(); a.add_argument('derust'); a.add_argument('-j', type=int, default=4); a.add_argument('-s', type=int, default=0); a.add_argument('-n', type=int, default=200); a.add_argument('--show', type=int, help='print the program of a seed')
    a = a.parse_args()
    if a.show is not None: print(prog(random.Random(a.show))); return
    n = collections.Counter(); bad = 0
    with tempfile.TemporaryDirectory() as tmp, concurrent.futures.ThreadPoolExecutor(a.j) as ex:
        for seed, k, m in ex.map(lambda s: one(os.path.abspath(a.derust), tmp, s), range(a.s, a.s + a.n)):
            n[k] += 1
            if k in ('rejected', 'DIFFERENT'):
                bad += 1
                if bad <= 20: print(f'seed {seed}: {k} {m}'[:300])
    print(dict(n)); sys.exit(bad != 0 or n['same'] == 0)
main()
