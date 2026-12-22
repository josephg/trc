#!/usr/bin/env python3
# tools/latefuzz.py DERUST [-j JOBS] [-s FIRST_SEED] [-n PROGRAMS]: programs in which only a later statement shows what a
# reference refers to (a `str`, a slice, something thin), compared with rustc. Programs that rustc rejects do not count.
# With -g: generic fns with a parameter `T: ?Sized`, each called with several sized and unsized types.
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
GHEAD='''trait Len { fn n(&self) -> usize; fn me(&self) -> &Self { self } fn two(&self, o: &Self) -> usize { self.me().n() * 3 + o.n() + size_of_val(self) } fn opt(&self) -> Option<(&Self, u8)> { if self.n() > 1 { Some((self, 2)) } else { None } } }
impl Len for str { fn n(&self) -> usize { self.len() } } impl<T> Len for [T] { fn n(&self) -> usize { self.len() + 1 } }
impl Len for u64 { fn n(&self) -> usize { *self as usize } } impl Len for (u8, u16) { fn n(&self) -> usize { self.0 as usize } fn me(&self) -> &Self { show(77); self } }
impl<T: Len + ?Sized> Len for &T { fn n(&self) -> usize { (**self).n() + 10 } }
fn n1<T: Len + ?Sized>(t: &T) -> usize { t.n() } fn two<T: Len + ?Sized>(t: &T, o: &T) -> usize { t.two(o) } fn opt<T: ?Sized + Len>(t: &T) -> Option<(&T, u8)> { t.opt() }
fn go<T: ?Sized + Len>(h: &H<T>) -> usize { h.go() }
struct H<'a, T: ?Sized> { a: u8, r: &'a T, o: Option<&'a T> }
#[repr(C)] struct W<T: ?Sized> { a: u8, b: u32, t: T } #[repr(transparent)] struct N<T: ?Sized>(T);
impl<T: ?Sized + Len> Len for W<T> { fn n(&self) -> usize { self.t.n() + self.a as usize } } impl<T: ?Sized> N<T> { fn new(t: &T) -> &N<T> { unsafe { &*(t as *const T as *const N<T>) } } fn t(&self) -> &T { let N(t) = self; t } }
trait Q { type O: ?Sized; fn o(&self) -> &Self::O; fn oo(&self) -> (u8, &Self::O) { (1, self.o()) } } impl<T: ?Sized> Q for T { type O = N<T>; fn o(&self) -> &N<T> { N::new(self) } }
fn vq<X: Q + ?Sized>(x: &X) -> usize { let o = x.o(); let c = || size_of_val(o); let (_, p) = x.oo(); c() * 10 + align_of_val(p) }
impl<'a, T: ?Sized + Len> H<'a, T> { fn go(&self) -> usize { let H { a, r, .. } = self; *a as usize + r.n() + self.o.map_or(5, |x| x.two(r)) } }
'''
GPAIRS=['"abc", "de"','&[1u16, 2, 3][..], &[4][..]','&7u64, &9','&(1u8, 2u16), &(3, 4)','&"pq", &"r"','&[(1u8, 2u32); 3][..], &[][..]','"", "x"','&W { a: 1, b: 2, t: [1u8, 2, 3] } as &W<[u8]>, &W { a: 2, b: 2, t: [5] }','&W { a: 1, b: 2, t: W { a: 3, b: 4, t: [1u64, 2] } } as &W<W<[u64]>>, &W { a: 1, b: 2, t: W { a: 3, b: 4, t: [] } }','&W { a: 1, b: 2, t: 9u64 }, &W { a: 1, b: 2, t: 8 }']
def prog(r, gen=False):
    ptrs=['t','u','&*t','&*u','id(t)','t.me()','sel(t, u, true)','h.r'] if gen else PTR
    cnt=[0]
    def v():
        cnt[0]+=1; return 'v%d'%cnt[0]
    # use: statements that look at reference expression e (of type &_)
    def use(e,d=0):
        k=r.randrange(22 if gen else 15)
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
        if k==15: return f'show(n1({e})); show(two({e}, {e})); '
        if k==16: return f'if let Some(({x}, {x}k)) = opt({e}) {{ show({x}k as usize); {use(x,d+1)} }}'
        if k==17: return f'let {x} = H {{ a: 1, r: {e}, o: {r.choice(["None",f"Some({e})"])} }}; show(go(&{x})); let {x}c = |q: &T| q.n() + n1({x}.r); show({x}c({e}));'
        if k==18: return f'let {x} = N::new({e}); show(size_of_val({x})); '+use(r.choice([f'(&{x}.0)',f'{x}.t()']),d+1)
        if k==19: return f'let N({x}) = N::new({e}); '+use(x,d+1)
        if k==20: return f'show(vq({e})); let {x} = {e}.oo().1; show({x}.t().n());'
        if k==21: return f'let {x} = {e}.o(); let {x}c = || {{ {use(f"{x}.t()",d+1)} }}; {x}c();'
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
        e=r.choice(ptrs); f,p,b=shape(); u=' '.join(use(x) for x in b); o=v(); i=v(); k=r.randrange(8)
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
    if gen:
        for j in range(3): fs.append(f'fn f{j}<T: ?Sized + Len>(t: &T, u: &T) {{ let h = H {{ a: 3, r: u, o: Some(t) }}; show(h.go()); {block()} {block()} }}')
        return HEAD+GHEAD+'\n'.join(fs)+'\nfn main() { '+' '.join(f'f{j}({p});' for j in range(3) for p in r.sample(GPAIRS,4))+' }\n'
    for j in range(4): fs.append(f'fn f{j}{r.choice(["","","<T>"])}() {{ {block()} }}')
    return HEAD+'\n'.join(fs)+'\nfn main() { '+' '.join(f'f{j}{"::<u8>" if f"fn f{j}<T>" in fs[j] else ""}();' for j in range(4))+' }\n'
def run(cmd, t):
    try: p = subprocess.run(cmd, capture_output=True, timeout=t, preexec_fn=lambda: resource.setrlimit(resource.RLIMIT_CPU, (20, 20)))
    except subprocess.TimeoutExpired: return 'timeout', b'', b''
    return p.returncode, p.stdout, p.stderr
def one(derust, tmp, seed, gen):
    b = os.path.join(tmp, str(seed))
    try:
        with open(b + '.rs', 'w') as f: f.write(prog(random.Random(seed), gen))
        if run(['rustc', '--edition', '2021', '-A', 'warnings', b + '.rs', '-o', b + '.r'], 60)[0] != 0: return seed, 'invalid', ''
        c, _, e = run([derust, b + '.rs', '-o', b + '.d'], 10)
        if c != 0: return seed, 'rejected', e.decode(errors='replace').split('\n')[0]
        x, y = run([b + '.r'], 10)[:2], run([b + '.d'], 10)[:2]
        return seed, 'same' if x == y else 'DIFFERENT', '' if x == y else f'{x} {y}'
    finally:
        for e in ('.rs', '.r', '.d'):
            if os.path.exists(b + e): os.remove(b + e)
def main():
    a = argparse.ArgumentParser(); a.add_argument('derust'); a.add_argument('-g', action='store_true'); a.add_argument('-j', type=int, default=4); a.add_argument('-s', type=int, default=0); a.add_argument('-n', type=int, default=200); a.add_argument('--show', type=int, help='print the program of a seed')
    a = a.parse_args()
    if a.show is not None: print(prog(random.Random(a.show), a.g)); return
    n = collections.Counter(); bad = 0
    with tempfile.TemporaryDirectory() as tmp, concurrent.futures.ThreadPoolExecutor(a.j) as ex:
        for seed, k, m in ex.map(lambda s: one(os.path.abspath(a.derust), tmp, s, a.g), range(a.s, a.s + a.n)):
            n[k] += 1
            if k in ('rejected', 'DIFFERENT'):
                bad += 1
                if bad <= 20: print(f'seed {seed}: {k} {m}'[:300])
    print(dict(n)); sys.exit(bad != 0 or n['same'] == 0)
main()
