#!/usr/bin/env python3
# tools/latefuzz.py DERUST [-j JOBS] [-s FIRST_SEED] [-n PROGRAMS]: programs in which only a later statement shows what a
# reference refers to (a `str`, a slice, something thin), compared with rustc. Programs that rustc rejects do not count.
# With -g: generic fns with a parameter `T: ?Sized`, each called with several sized and unsized types.
# --flags=-O: options for DERUST.
# With -d: random traits, supertraits, associated types and impls, all used through `dyn`.
import argparse, collections, concurrent.futures, os, random, resource, subprocess, sys, tempfile
import rustversion  # rustc of the version that we follow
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
        if late[0] and k in (10,16,18,20,21): k=r.choice([1,2,3,6,8,9,14]) # these ask for the type of `e` at once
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
        if late[0] and k==5: k=6 # nor may the pattern be one of an array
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
    late=[False]
    def block():
        e=r.choice(ptrs); k=r.randrange(8); late[0]=k in (0,1,5,6); f,p,b=shape(); o=v(); i=v(); u=' '.join(use(x) for x in b); late[0]=k in (2,3,7)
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
DHEAD='''use std::mem::{size_of_val, align_of_val, ManuallyDrop};
extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: usize) { if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn show(n: usize) { num(n); unsafe { putchar(32); } }
trait Enc { fn enc(&self) -> usize; }
impl Enc for usize { fn enc(&self) -> usize { *self % 9973 } } impl Enc for u8 { fn enc(&self) -> usize { *self as usize } } impl Enc for u32 { fn enc(&self) -> usize { *self as usize % 9973 } } impl Enc for () { fn enc(&self) -> usize { 1 } }
impl Enc for f64 { fn enc(&self) -> usize { (*self * 4.0) as usize } } impl Enc for u128 { fn enc(&self) -> usize { (*self >> 64) as usize + *self as usize % 9973 } } impl Enc for [u16; 3] { fn enc(&self) -> usize { self[0] as usize + self[2] as usize * 3 } }
impl<A: Enc, B: Enc> Enc for (A, B) { fn enc(&self) -> usize { self.0.enc() * 7 + self.1.enc() } } impl<T: Enc> Enc for Option<T> { fn enc(&self) -> usize { match self { Some(x) => x.enc() + 1, None => 0 } } } impl Enc for str { fn enc(&self) -> usize { self.len() * 10 } } impl<T: Enc + ?Sized> Enc for &T { fn enc(&self) -> usize { (**self).enc() + 2 } }
struct D(usize); impl Drop for D { fn drop(&mut self) { show(self.0 + 500); } }
struct W<T: ?Sized> { a: u8, b: u16, t: T }
struct V<T: ?Sized> { d: D, w: W<T> }
'''
def dynprog(r):
    TY=[('usize',['7usize','123']),('u8',['3u8','200']),('u32',['9u32']),('()',['()']),('f64',['1.5','2.25']),('u128',['5u128 << 64','77u128']),('[u16; 3]',['[1u16, 2, 3]']),('(u8, usize)',['(4u8, 9usize)']),('Option<u32>',['Some(5u32)','None']),('(u32, [u16; 3])',['(6u32, [4u16; 3])']),('&str',['"ab"','"xyz"'])]
    rty=lambda ref=True: r.choice(TY if ref else TY[:-1])
    n=r.randint(2,5); X=r.random; tr=[]
    for i in range(n):
        sup=[(j,r.choice(['X','u8','u32']) if X()<.6 else 'X') for j in r.sample(range(i),min(i,r.choice([0,1,1,2,2,3])))]
        gen=X()<.4; own=[(j,p if gen or p!='X' else 'u8') for j,p in sup]
        o=rty(False)[0] if X()<.35 else None; ms=[]
        for j in range(r.randint(1 if not own else 0,3)):
            args=[rty() for _ in range(r.randint(0,3))]; ret=rty(False)
            ms.append(dict(name=f'm{i}_{j}',mut=X()<.4,args=args,ret=ret,x=gen and X()<.5,prov=X()<.35,sized=X()<.12,o=o is not None and X()<.6))
        tr.append(dict(i=i,sup=own,gen=gen,o=o,ms=ms,auto=X()<.15))
    def closure(i,p,out):
        if (i,p) in out: return out
        out.append((i,p))
        for j,q in tr[i]['sup']: closure(j,(p if q=='X' else q) if tr[j]['gen'] else None,out)
        return out
    def dname(i,p):
        l=[p] if tr[i]['gen'] else []; done=set()
        for j,q in closure(i,p,[]):
            if tr[j]['o'] and j not in done: done.add(j); l.append(f"O{j} = {tr[j]['o']}")
        return f'T{i}'+('<'+', '.join(l)+'>' if l else '')
    VAL={'u8':'11u8','u32':'12u32'}
    def call(m,recv,p): return f"{recv}.{m['name']}({', '.join([r.choice(a[1]) for a in m['args']]+([VAL[p] if p in VAL else 'x'] if m['x'] else []))})"
    out=[DHEAD]
    for t in tr:
        i=t['i']; b=[f"T{j}<{q}>" if tr[j]['gen'] else f'T{j}' for j,q in t['sup']]+(['Send'] if t['auto'] else [])
        s=f"trait T{i}{'<X: Enc + Copy>' if t['gen'] else ''}{': '+' + '.join(b) if b else ''} {{ "
        if t['o']: s+=f'type O{i}: Enc; fn o{i}(&self) -> Self::O{i}; '
        for m in t['ms']:
            sig=f"fn {m['name']}(&{'mut ' if m['mut'] else ''}self{''.join(f', a{k}: {a[0]}' for k,a in enumerate(m['args']))}{', x: X' if m['x'] else ''}) -> {m['ret'][0]}{' where Self: Sized' if m['sized'] else ''}"
            m['sig']=sig; m['body']=f"{{ show({'+'.join([str(r.randint(1,90))]+[f'a{k}.enc()' for k in range(len(m['args']))]+(['x.enc()'] if m['x'] else []))}); "
            s+=sig+(' '+m['body']+(f"show(self.o{i}().enc()); " if t['o'] and not m['sized'] else '')+f"{r.choice(m['ret'][1])} }} " if m['prov'] else '; ')
        out.append(s+'}')
    ST=['u8','(u64, u8)','','[u8; 5]','D','(u8, D)','u128','(D, D)','usize']; EX={'u8':'2u8','(u64, u8)':'(3u64, 4u8)','':'','[u8; 5]':'[5u8; 5]','D':'D(6)','(u8, D)':'(7u8, D(8))','u128':'9u128','(D, D)':'(D(10), D(11))','usize':'12usize'}
    ss=[(k,r.choice(ST),X()<.2) for k in range(r.randint(1,3))]
    for k,f,al in ss:
        out.append(f"{'#[repr(align(16))] ' if al else ''}struct S{k}(usize{', '+f if f else ''});")
        for t in tr:
            i=t['i']; s=f"impl{'<X: Enc + Copy>' if t['gen'] else ''} T{i}{'<X>' if t['gen'] else ''} for S{k} {{ "
            if t['o']: s+=f"type O{i} = {t['o']}; fn o{i}(&self) -> {t['o']} {{ {next(a[1][0] for a in TY if a[0]==t['o'])} }} "
            for m in t['ms']:
                if not m['prov'] or X()<.3: s+=m['sig'].replace(' where Self: Sized','' if X()<.5 else ' where Self: Sized')+' '+m['body']+f"{'self.0 += 1; ' if m['mut'] else ''}show(self.0); {r.choice(m['ret'][1])} }} "
            out.append(s+'}')
    def calls(i,p,recv):
        l=[]
        for j,q in closure(i,p,[]):
            if tr[j]['o'] and not tr[j]['gen']: l.append(f'show({recv}.o{j}().enc());')
            for m in tr[j]['ms']:
                if m['sized']: continue
                # Two instances of one generic trait make `x.m()` ambiguous.
                if sum(a==j for a,_ in closure(i,p,[]))>1: l.append(f"show({call(m,f'T{j}::<{q}>',q).replace('(',f'(&{chr(109)+chr(117)+chr(116)+chr(32) if m[chr(109)+chr(117)+chr(116)] else str()}*{recv}, ',1).replace(', )',')')}.enc());")
                else: l.append(f'show({call(m,recv,q)}.enc());')
        r.shuffle(l); return ' '.join(l[:6])
    main=[]
    for t in tr:
        i=t['i']; p=r.choice(['u8','u32']) if t['gen'] else None; d=dname(i,p); cl=closure(i,p,[])
        up=' '.join(f"{{ let y: &mut dyn {dname(j,q)} = &mut *x; {calls(j,q,'y')} show(size_of_val(y)); }}" for j,q in r.sample(cl,min(len(cl),3)))
        out.append(f"fn t{i}(x: &mut dyn {d}) {{ show(size_of_val(x)); show(align_of_val(x)); {calls(i,p,'x')} {up} }}")
        b=f"T{i}{f'<{p}>' if p else ''}"
        out.append(f"fn g{i}<Q: ?Sized + {b}>(x: &mut Q) {{ show(size_of_val(x)); {calls(i,p,'x')} }}")
        out.append(f"fn w{i}(x: &mut V<dyn {d}>) {{ show(size_of_val(x)); show(align_of_val(&x.w)); show(x.d.0 + x.w.a as usize + x.w.b as usize); {{ let y = &mut x.w.t; {calls(i,p,'y')} }} g{i}(&mut x.w.t); }}")
        for k,f,al in ss:
            e=f"S{k}({r.randint(1,99)}{', '+EX[f] if f else ''})"
            main.append(f'{{ let mut s = {e}; t{i}(&mut s); g{i}(&mut s); {{ let x: &mut dyn {d} = &mut s; g{i}(x); }} }}')
            main.append(f'{{ let mut s = V {{ d: D(20), w: W {{ a: 1, b: 2, t: {e} }} }}; w{i}(&mut s); }}')
            if X()<.5: main.append(f"{{ let mut s = ManuallyDrop::new({e}); let x: &mut (dyn {d} + Send) = &mut *s; unsafe {{ std::ptr::drop_in_place(x); }} }}")
            if X()<.5: main.append(f"{{ let mut s = ManuallyDrop::new(V {{ d: D(21), w: W {{ a: 1, b: 2, t: {e} }} }}); let x: &mut V<dyn {d}> = &mut *s; unsafe {{ std::ptr::drop_in_place(x); }} }}")
            # Closures that capture a boxed object, a box of one, and the last field of a struct in a box.
            main.append(f"{{ let mut b: Box<dyn {d}> = Box::new({e}); {{ let c = || size_of_val(&*b); show(c()); }} {{ let mut c = || t{i}(&mut *b); c(); }} let mut b = Box::new(b); (|| {{ let c = || size_of_val(&**b); show(c()); }})(); (|| g{i}(&mut **b))(); let c = move || {{ let mut b = b; g{i}(&mut **b); }}; show(size_of_val(&c)); c(); }}")
            main.append(f"{{ let mut o: Box<V<dyn {d}>> = Box::new(V {{ d: D(22), w: W {{ a: 1, b: 2, t: {e} }} }}); (|| w{i}(&mut o))(); {{ let mut c = || g{i}(&mut o.w.t); c(); }} let c = || o.w.b as usize + size_of_val(&o.w.t); show(c()); }}")
    r.shuffle(main)
    return '\n'.join(out)+'\nfn main() {\n'+'\n'.join(main)+'\n}\n'
def run(cmd, t):
    try: p = subprocess.run(cmd, capture_output=True, timeout=t, preexec_fn=lambda: resource.setrlimit(resource.RLIMIT_CPU, (20, 20)))
    except subprocess.TimeoutExpired: return 'timeout', b'', b''
    return p.returncode, p.stdout, p.stderr
def make(seed, gen): r = random.Random(seed); return dynprog(r) if gen == 'd' else prog(r, gen)
def one(derust, flags, tmp, seed, gen):
    b = os.path.join(tmp, str(seed))
    try:
        with open(b + '.rs', 'w') as f: f.write(make(seed, gen))
        if run(['rustc', '--edition', '2021', '-A', 'warnings', b + '.rs', '-o', b + '.r'], 60)[0] != 0: return seed, 'invalid', ''
        c, _, e = run([derust, *flags, b + '.rs', '-o', b + '.d'], 10)
        if c != 0: return seed, 'rejected', e.decode(errors='replace').split('\n')[0]
        x, y = run([b + '.r'], 10)[:2], run([b + '.d'], 10)[:2]
        return seed, 'same' if x == y else 'DIFFERENT', '' if x == y else f'{x} {y}'
    finally:
        for e in ('.rs', '.r', '.d'):
            if os.path.exists(b + e): os.remove(b + e)
def main():
    a = argparse.ArgumentParser(); a.add_argument('derust'); a.add_argument('--flags', default=''); a.add_argument('-g', action='store_true'); a.add_argument('-d', dest='g', action='store_const', const='d'); a.add_argument('-j', type=int, default=4); a.add_argument('-s', type=int, default=0); a.add_argument('-n', type=int, default=200); a.add_argument('--show', type=int, help='print the program of a seed')
    a = a.parse_args()
    if a.show is not None: print(make(a.show, a.g)); return
    n = collections.Counter(); bad = 0
    with tempfile.TemporaryDirectory() as tmp, concurrent.futures.ThreadPoolExecutor(a.j) as ex:
        for seed, k, m in ex.map(lambda s: one(os.path.abspath(a.derust), a.flags.split(), tmp, s, a.g), range(a.s, a.s + a.n)):
            n[k] += 1
            if k in ('rejected', 'DIFFERENT'):
                bad += 1
                if bad <= 20: print(f'seed {seed}: {k} {m}'[:300])
    print(dict(n)); sys.exit(bad != 0 or n['same'] == 0)
main()
