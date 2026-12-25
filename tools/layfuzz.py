#!/usr/bin/env python3
"""layfuzz.py --cc COMPILER [-n COUNT] [-s SEED] [-j JOBS] [--tmp DIR] [--keep] [--sizes] [--words] [-t TARGET]
Random structs, enums, tuples and arrays. A program prints size, alignment and offsets of all of them, then sends values of each through locals, statics, constants, generic fns, `==`, `clone`,
matches by value and by `ref mut`, and prints what it finds. The output must be that of the same program built by rustc. `--sizes`: only the first part. `--simd`: with vectors too.
`--words`: another program: values with a niche (`Option` of a reference, `Box`, `NonNull`, `NonZero`, `bool`, .., in structs too) go through small fns that are inlined and are
read again through a union or `transmute` as integers and raw pointers, in between as what they are: what a type says of one value may not be believed of the word."""
import argparse, os, random, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import rustversion  # rustc of the version that we follow
os.environ['RUSTC_BOOTSTRAP'] = '1'  # for features and `-Z`
PRE = '''#![allow(warnings)]
use std::cell::{Cell, UnsafeCell}; use std::num::NonZero; use std::mem::{size_of, align_of, ManuallyDrop, MaybeUninit};
extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: u64) { if n >= 10 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn out(n: u64) { num(n); unsafe { putchar(32); } }
fn nl() { unsafe { putchar(10); } }
fn mix(h: u64, x: u64) -> u64 { (h ^ x).wrapping_mul(0x9E3779B97F4A7C15) ^ h >> 29 }
#[inline(never)] fn id<T>(t: T) -> T { t }
#[inline(never)] fn some<T>(t: T) -> Option<T> { Some(t) }
#[inline(never)] fn none<T>() -> Option<T> { None }
#[inline(never)] fn is<T>(t: &Option<T>) -> bool { match t { Some(_) => true, None => false } }
#[inline(never)] fn take<T>(t: Option<T>, d: T) -> T { match t { None => d, Some(x) => x } }
#[inline(never)] fn ok<T, E>(t: Result<T, E>) -> Option<T> { if let Ok(x) = t { some(x) } else { None } }
fn f0() -> u64 { 11 } fn f1() -> u64 { 22 }
static X: [u8; 4] = [1, 2, 3, 4];
trait Dn { fn dn(&self) -> u64 { 7 } } impl<T> Dn for T { fn dn(&self) -> u64 { size_of::<T>() as u64 } }
#[derive(Clone, Copy, PartialEq)] enum Void {}
#[derive(Clone, Copy, PartialEq)] enum C2 { A, B } #[derive(Clone, Copy, PartialEq)] enum C3 { A = -1, B = 5, C = 300 } #[derive(Clone, Copy, PartialEq)] #[repr(u8)] enum CU { A = 3, B, C }
#[derive(Clone, Copy, PartialEq)] enum One { A }
union Un<T> { v: ManuallyDrop<T>, b: [u8; 3], n: () } #[repr(C)] union Uc<T> { b: u16, v: ManuallyDrop<T> } #[repr(align(8))] union Ua<T> { v: ManuallyDrop<T>, w: ManuallyDrop<(T, bool)> }
'''
class T:
    """rs: its name. val(r): an expression, or None. h(e): statements that mix the place `e` into `h`. cp: `Copy` and `PartialEq`. un: no values. st: allowed in statics"""
    def __init__(s, rs, val, h, cp=True, un=False, st=True, sized=True): s.rs, s.val, s.h, s.cp, s.un, s.st = rs, val, h, cp, un, st
def ints(n, b, sg): return T(n, lambda r: str(r.choice([0, 1, 2, (1 << b - sg) - 1, r.getrandbits(b - sg)])) + n, lambda e: f'h = mix(h, {e} as u64);')
PRIM = [ints('u8', 8, 0), ints('i8', 8, 1), ints('u16', 16, 0), ints('u32', 32, 0), ints('i32', 32, 1), ints('u64', 64, 0), ints('usize', 32, 0), ints('u128', 128, 0), ints('i128', 128, 1)]
BOOL = T('bool', lambda r: r.choice(['true', 'false']), lambda e: f'h = mix(h, {e} as u64);')
NICHE = [BOOL, BOOL, T('char', lambda r: r.choice(["'a'", "'\\0'", "'\\u{10ffff}'", "'\\u{d7ff}'"]), lambda e: f'h = mix(h, {e} as u64);'),
    T("&'static u8", lambda r: f'&{r.randint(0, 255)}', lambda e: f'h = mix(h, *{e} as u64);'), T("&'static [u8]", lambda r: r.choice(['(&[] as &[u8])', '(&[1u8, 2] as &[u8])', '(&[7u8] as &[u8])']), lambda e: f'h = mix(h, {e}.len() as u64); for x in {e}.iter() {{ h = mix(h, *x as u64); }}'),
    T("&'static str", lambda r: r.choice(['""', '"ab"']), lambda e: f'h = mix(h, {e}.len() as u64);'), T('fn() -> u64', lambda r: r.choice(['f0 as fn() -> u64', 'f1 as fn() -> u64']), lambda e: f'h = mix(h, ({e})());', cp=False),
    T("&'static dyn Dn", lambda r: r.choice(['(&5u8 as &dyn Dn)', '(&7u32 as &dyn Dn)']), lambda e: f'h = mix(h, {e}.dn());', cp=False, st=False), T('*const dyn Dn', lambda r: r.choice(['(&5u8 as &dyn Dn as *const dyn Dn)', '(&7u32 as &dyn Dn as *const dyn Dn)']), lambda e: f'h = mix(h, unsafe {{ (*{e}).dn() }});', cp=False, st=False),
    T('C2', lambda r: r.choice(['C2::A', 'C2::B']), lambda e: f'h = mix(h, {e} as u64);'), T('C3', lambda r: r.choice(['C3::A', 'C3::B', 'C3::C']), lambda e: f'h = mix(h, {e} as i64 as u64);'), T('CU', lambda r: r.choice(['CU::A', 'CU::B', 'CU::C']), lambda e: f'h = mix(h, {e} as u64);')]
ODD = [T('()', lambda r: '()', lambda e: ''), T('One', lambda r: 'One::A', lambda e: f'h = mix(h, {e} as u64);'), T('Void', lambda r: None, lambda e: '', un=True), T('f64', lambda r: r.choice(['0.0', '1.5', '-2.0']), lambda e: f'h = mix(h, ({e} * 4.0) as i64 as u64);'), T('f32', lambda r: '0.25', lambda e: f'h = mix(h, ({e} * 4.0) as u64);')]
NZ = [T(f'NonZero<{n}>', lambda r, n=n, b=b: f'NonZero::<{n}>::new({r.choice([1, 2, 1 << b - 2, 1 << b // 2, r.getrandbits(b - 2) + 1])}).unwrap()', lambda e, b=b: f'h = mix(mix(h, {e}.get() as u64), ({e}.get() >> {b // 2}) as u64);')
    for n, b in (('u8', 8), ('i32', 32), ('u64', 64), ('u128', 128), ('i128', 128), ('u128', 128))]
# With `--simd`: vectors, on their own and in all that is made of types.
VEC = [T(f'V<{e}, {n}>', lambda r, e=e, n=n: 'V([' + ', '.join(str(r.randrange(100)) + '.0' * (e[0] == 'f') for _ in range(n)) + '])', lambda q, e=e, n=n: f'for x in unsafe {{ *(&{q} as *const _ as *const [{e}; {n}]) }} {{ h = mix(h, x as u64); }}')
    for e, n in (('u8', 16), ('i8', 8), ('u16', 4), ('u32', 4), ('u32', 2), ('f32', 4), ('f32', 8), ('f64', 2), ('u64', 4), ('u64', 1), ('i32', 3), ('u8', 5), ('usize', 2), ('i64', 8))]
VPRE = """#[repr(simd)] struct V<T, const N: usize>([T; N]); impl<T: Copy, const N: usize> Copy for V<T, N> {} impl<T: Copy, const N: usize> Clone for V<T, N> { fn clone(&self) -> Self { *self } }
impl<T: Copy + PartialEq, const N: usize> PartialEq for V<T, N> { fn eq(&self, o: &Self) -> bool { unsafe { *(self as *const _ as *const [T; N]) == *(o as *const _ as *const [T; N]) } } }
"""
class Gen:
    def __init__(s, seed, simd=False):
        s.big = False  # Are there discriminants from 2^62 on? They leave no niche with us, unlike rustc: then no layouts are told.
        s.r = random.Random(seed); s.simd = simd; s.defs, s.named, s.anon = [], [], []; s.n = 0
        for _ in range(26): s.item()
        for _ in range(12): s.anon.append(s.ty(2))
        s.tails = [s.tail(i) for i in range(8)]
    def ty(s, d=2):
        r, x = s.r, s.r.random()
        if s.simd and r.random() < .15: return r.choice(VEC)
        if d == 0 or x < .30: return r.choice(PRIM)
        if x < .55: return r.choice(NICHE if r.random() < .8 else NZ)
        if x < .60: return r.choice(ODD)
        if x < .72 and s.named: return r.choice(s.named)
        if x < .78:
            e, n = s.ty(d - 1), r.choice([0, 1, 2, 3])
            def val(r, e=e, n=n): l = [e.val(r) for _ in range(n)]; return None if None in l else '[' + ', '.join(l) + ']'
            return T(f'[{e.rs}; {n}]', val, lambda q, e=e, n=n: ' '.join(e.h(f'{q}[{i}]') for i in range(n)), e.cp, e.un and n > 0, e.st)
        if x < .81:
            e, w = s.ty(d - 1), r.choice(['Un', 'Uc', 'Ua', 'ManuallyDrop'])
            if w == 'ManuallyDrop': return T(f'ManuallyDrop<{e.rs}>', lambda r: (lambda v: v and f'ManuallyDrop::<{e.rs}>::new({v})')(e.val(r)), lambda q: f'{{ let q = &*{q}; {e.h("(*q)")} }}', False, e.un, e.st)
            return T(f'{w}<{e.rs}>', lambda r: (lambda v: v and f'{w}::<{e.rs}> {{ v: ManuallyDrop::new({v}) }}')(e.val(r)), lambda q: f'{{ let q = unsafe {{ &*{q}.v }}; {e.h("(*q)")} }}', False, False, e.st)
        if x < .87: return s.tup([s.ty(d - 1) for _ in range(r.randint(2, 4))])
        if x < .95: return s.opt(s.ty(d - 1))
        if x < .97:
            a, b = s.ty(d - 1), s.ty(d - 1)
            def val(r, a=a, b=b):
                l = [x for x in [('Ok', a.val(r)), ('Err', b.val(r))] if x[1]]
                if not l: return None
                n, v = r.choice(l); return f'Ok::<{a.rs}, {b.rs}>({v})' if n == 'Ok' else f'Err::<{a.rs}, {b.rs}>({v})'
            return T(f'Result<{a.rs}, {b.rs}>', val, lambda q, a=a, b=b: f'match &{q} {{ Ok(a) => {{ h = mix(h, 5); {a.h("(*a)")} }} Err(b) => {{ h = mix(h, 6); {b.h("(*b)")} }} }}', a.cp and b.cp, a.un and b.un, a.st and b.st)
        e = s.ty(d - 1); w = r.choice(['Cell', 'UnsafeCell', 'MaybeUninit'])
        if w == 'Cell' and not e.cp: w = 'MaybeUninit'
        get = {'Cell': lambda q: f'let q = {q}.get(); {e.h("q")}', 'UnsafeCell': lambda q: f'let q = unsafe {{ &*{q}.get() }}; {e.h("(*q)")}', 'MaybeUninit': lambda q: f'let q = unsafe {{ &*{q}.as_ptr() }}; {e.h("(*q)")}'}[w]
        return T(f'{w}<{e.rs}>', lambda r: (lambda v: v and f'{w}::<{e.rs}>::new({v})')(e.val(r)), lambda q: f'{{ {get(q)} }}', False, e.un and w != 'MaybeUninit', w == 'MaybeUninit' and e.st)
    def tail(s, i):
        """A struct with an unsized last field, seen as `[E]` (or `str`) through a pointer, after a struct with an array there where that can be: (definitions, statements)."""
        r = s.r; e = r.choice(PRIM + NICHE[:3]); fs = [s.ty(1) for _ in range(r.randint(0, 5))]; n = r.randint(0, 4); rep = r.choice([''] * 6 + ['C', 'C', 'align(16)'])
        kind = r.choice(['gen', 'gen', 'nest', 'opt', 'fix'])
        g = '' if kind == 'fix' else '<T: ?Sized>'; last = {'gen': 'T', 'opt': 'T', 'nest': f'I{i}<T>', 'fix': r.choice(['str', f'[{e.rs}]'])}[kind]
        d = (f'struct I{i}<T: ?Sized> {{ x: u16, y: {r.choice(PRIM).rs}, t: T }}\n' if kind == 'nest' else '') + (f'#[repr({rep})] ' if rep else '') + f'struct U{i}{g} {{ ' + ''.join(f'f{k}: {t.rs}, ' for k, t in enumerate(fs)) + f't: {last} }}\n'
        t, u = (f'U{i}', f'U{i}') if kind == 'fix' else (f'U{i}<[{e.rs}; {n}]>', f'U{i}<[{e.rs}]>')
        names = [f'f{k}' for k in range(len(fs))] + ['t'] + (['t.x', 't.y', 't.t'] if kind == 'nest' else [])
        off = lambda p: ' '.join(f'out(unsafe {{ &raw const (*{p}).{k} }} as *const u8 as usize as u64 - {p} as *const u8 as usize as u64);' for k in names)
        x = f'out({900 + i}); out(size_of::<&{u}>() as u64); out(size_of::<Option<&{u}>>() as u64); out(size_of::<Option<std::ptr::NonNull<{u}>>>() as u64); out(size_of::<*const {u}>() as u64); out(size_of::<Option<*const {u}>>() as u64);'
        if kind == 'fix': x += f' let b = [0u128; 256]; let p = std::ptr::slice_from_raw_parts(&b as *const _ as *const u8, {n}) as *const {u}; {off("p")}'
        else: x += f' out(size_of::<{t}>() as u64); out(size_of::<Option<{t}>>() as u64); let m = MaybeUninit::<{t}>::uninit(); let q = m.as_ptr(); {off("q")} let p: *const {u} = q; {off("p")} let d = q as *const {t.split("<")[0]}<dyn Dn>; {off("d")} out(std::mem::size_of_val(unsafe {{ &*d }}) as u64); out(std::mem::align_of_val(unsafe {{ &*d }}) as u64); out(size_of::<Option<*const {t.split("<")[0]}<dyn Dn>>>() as u64);'
        # The size asks for a reference, never for the values.
        x += ' let v = unsafe { &*p }; out(std::mem::size_of_val(v) as u64); out(std::mem::align_of_val(v) as u64);'
        return d, f'fn u{i}() {{ {x} nl(); }}', f'u{i}();'
    def tup(s, l):
        def val(r): v = [t.val(r) for t in l]; return None if None in v else '(' + ', '.join(v) + ')'
        return T('(' + ', '.join(t.rs for t in l) + ')', val, lambda q: ' '.join(t.h(f'{q}.{i}') for i, t in enumerate(l)), all(t.cp for t in l), any(t.un for t in l), all(t.st for t in l))
    def opt(s, e):
        def val(r): v = e.val(r); return f'Some::<{e.rs}>({v})' if v and r.random() < .7 else f'None::<{e.rs}>'
        return T(f'Option<{e.rs}>', val, lambda q: f'match &{q} {{ None => {{ h = mix(h, 3); }} Some(a) => {{ h = mix(h, 4); {e.h("(*a)")} }} }}', e.cp, False, e.st)
    def item(s):
        r = s.r; n = f'T{s.n}'; s.n += 1
        if r.random() < .45:
            fs = [s.ty() for _ in range(r.choice([0, 1, 1, 2, 3, 3, 4, 5, 6]))]; cp = all(t.cp for t in fs)
            rep = r.choice([''] * 8 + ['C', 'C', 'align(4)', 'align(16)', 'align(32)', 'align(128)'])
            if len(fs) == 1 and r.random() < .3: rep = 'transparent'
            g = ''; tys = [t.rs for t in fs]
            if fs and rep in ('', 'C') and r.random() < .3: g = '<T>'; k = r.randrange(len(fs)); targ = fs[k].rs; tys[k] = 'T'
            s.defs.append((f'#[repr({rep})] ' if rep else '') + ('#[derive(Clone, Copy, PartialEq)] ' if cp else '') + f'struct {n}{g} {{ ' + ', '.join(f'f{i}: {t}' for i, t in enumerate(tys)) + ' }')
            def val(r): v = [t.val(r) for t in fs]; return None if None in v else f'{n} {{ ' + ', '.join(f'f{i}: {x}' for i, x in enumerate(v)) + ' }'
            t = T(n + (f'<{targ}>' if g else ''), val, lambda q: ' '.join(t.h(f'{q}.f{i}') for i, t in enumerate(fs)), cp, any(t.un for t in fs), all(t.st for t in fs)); t.off = len(fs)
        else:
            vs = [[s.ty() for _ in range(r.choice([0, 0, 1, 1, 1, 2, 3]))] for _ in range(r.choice([1, 2, 2, 3, 3, 4, 5, 9]))]; cp = all(t.cp for v in vs for t in v)
            rep = r.choice([''] * 9 + ['C', 'u8', 'i16', 'C, u8', 'align(8)', 'align(64)', 'u128', 'i128'])
            unit = not any(vs)
            if unit and rep == 'C, u8': rep = 'u8'
            ds = [None] * len(vs)
            if rep not in ('', 'align(8)') and unit or unit and r.random() < .5: ds = [r.choice([None, 5 * i + 1]) for i in range(len(vs))]
            if any(d is not None for d in ds): ds = [5 * i + 1 for i in range(len(vs))]
            if rep in ('u128', 'i128') and r.random() < .7: shift = r.choice([0, 40, 61, 64, 90]); s.big |= shift > 60; ds = [(5 * i + 1) << shift for i in range(len(vs))]
            s.defs.append((f'#[repr({rep})] ' if rep else '') + ('#[derive(Clone, Copy, PartialEq)] ' if cp else '') + f'enum {n} {{ ' + ', '.join(f'V{i}' + ('(' + ', '.join(t.rs for t in v) + ')' if v else '') + (f' = {ds[i]}' if ds[i] is not None else '') for i, v in enumerate(vs)) + ' }')
            def val(r):
                l = []
                for i, v in enumerate(vs):
                    x = [t.val(r) for t in v]
                    if None not in x: l.append(f'{n}::V{i}' + ('(' + ', '.join(x) + ')' if x else ''))
                return r.choice(l) if l else None
            def h(q): return f'match &{q} {{ ' + ' '.join(f'{n}::V{i}' + ('(' + ', '.join(f'a{j}' for j in range(len(v))) + ')' if v else '') + f' => {{ h = mix(h, {i + 10}); ' + ' '.join(t.h(f'(*a{j})') for j, t in enumerate(v)) + ' }' for i, v in enumerate(vs)) + ' }'
            t = T(n, val, h, cp, all(any(t.un for t in v) for v in vs), all(t.st for v in vs for t in v)); t.off = 0; t.vs = vs
            if unit: t.h0 = t.h; t.h = lambda q: t.h0(q) + f' h = mix(h, unsafe {{ std::mem::transmute_copy::<{n}, [u8; size_of::<{n}>()]>(&{q}) }}.len() as u64);' 
        s.named.append(t)
    def program(s, sizes):
        o, b, r = ['#![feature(repr_simd)]\n' * s.simd + PRE + VPRE * s.simd] + s.defs, [], s.r
        for d, f, c in s.tails: o += [d, f]; s.big or b.append(c)
        l = s.named + s.anon
        for i, t in enumerate(l):
            x = f'out({i}); out(size_of::<{t.rs}>() as u64); out(align_of::<{t.rs}>() as u64); out(size_of::<Option<{t.rs}>>() as u64); out(size_of::<Option<Option<{t.rs}>>>() as u64);'
            if getattr(t, 'off', 0): x += f' {{ let m = MaybeUninit::<{t.rs}>::uninit(); let p = m.as_ptr(); ' + ' '.join(f'out(unsafe {{ &raw const (*p).f{k} }} as *const u8 as usize as u64 - p as usize as u64);' for k in range(t.off)) + ' }'
            o.append(f'fn s{i}() {{ {x} nl(); }}'); s.big or b.append(f's{i}();')
            if sizes or t.un: continue
            v, w = t.val(r), t.val(r)
            if v is None or w is None: continue
            o.append(f'fn h{i}(x: &{t.rs}) -> u64 {{ let mut h = 1; {t.h("(*x)")} h }}')
            y = [f'let mut x: {t.rs} = {v}; out(h{i}(&x));', f'out(h{i}(&id({w})));', f'const K: {t.rs} = {v}; out(h{i}(&K));',
                f'let o = some::<{t.rs}>({w}); out(is(&o) as u64); if let Some(y) = &o {{ out(h{i}(y)); }} let p = none::<{t.rs}>(); out(is(&p) as u64); out(h{i}(&take(o, {v}))); out(h{i}(&take(p, {v})));',
                f'let l = [Some::<{t.rs}>({v}), None, Some({w})]; for e in l.iter() {{ match e {{ Some(y) => out(h{i}(y)), None => out(0) }} }}',
                f'let mut oo = Some(Some::<{t.rs}>({v})); match &oo {{ None => out(0), Some(None) => out(1), Some(Some(y)) => out(h{i}(y)) }} oo = Some(None); match &oo {{ None => out(0), Some(None) => out(1), Some(Some(y)) => out(2) }} oo = None; match &oo {{ None => out(0), Some(None) => out(1), Some(Some(y)) => out(2) }}',
                f'let mut q = Some::<{t.rs}>({v}); match q {{ Some(ref mut y) => *y = {w}, None => out(9) }} match &q {{ Some(y) => out(h{i}(y)), None => out(0) }} let z = q.take(); out(is(&q) as u64); out(is(&z) as u64);',
                f'let e: Result<{t.rs}, u16> = Err(7); out(is(&ok(e)) as u64); let e: Result<{t.rs}, u16> = Ok({w}); if let Some(y) = ok(e) {{ out(h{i}(&y)); }}', f'x = {w}; out(h{i}(&x));']
            if t.st: y.append(f'static S: {t.rs} = {w}; out(h{i}(&S)); static SO: [Option<{t.rs}>; 2] = [Some({v}), None]; for e in SO.iter() {{ match e {{ Some(y) => out(h{i}(y)), None => out(0) }} }}')
            if t.cp: y.append(f'let c = Clone::clone(&x); out((c == x) as u64); let d: {t.rs} = {v}; out((d == x) as u64); out((Some(c) == Some(d)) as u64); out((Some(c) == None) as u64); let c = Clone::clone(&Some(d)); out(is(&c) as u64);')
            if getattr(t, 'vs', None):
                for k, vv in enumerate(t.vs):
                    for j, f in enumerate(vv):
                        nv = f.val(r)
                        if nv: y.append(f'match x {{ {t.rs}::V{k}(' + '_, ' * j + 'ref mut a' + ', ..' * (j + 1 < len(vv)) + f') => *a = {nv}, _ => out(8) }} out(h{i}(&x));')
            o.append(f'fn v{i}() {{ {" ".join(y)} nl(); }}'); b.append(f'v{i}();')
        return '\n'.join(o) + '\nfn main() { ' + ' '.join(b) + ' }\n'
class Words:
    """What `None` is as a number is not promised, but we do as rustc. Of an address only is told whether it is null, and what is there."""
    B = [('&'"'static u32", ['&5u32', '&70000u32'], '*const u32'), ('Box<u32>', ['Box::new(5u32)', 'Box::new(9u32)'], '*const u32'), ('std::ptr::NonNull<u32>', ['std::ptr::NonNull::from(&6u32)'], '*const u32'), ("&'static str", ['"ab"', '""'], '*const u8'),
        ("&'static [u32]", ['(&[1u32, 2] as &[u32])', '(&[] as &[u32])'], '*const u8'), ("&'static dyn Dn", ['(&5u32 as &dyn Dn)'], '*const u8'), ('fn() -> u64', ['f0 as fn() -> u64', 'f1 as fn() -> u64'], '*const u8'), ("&'static &'static u8", ['&&3u8'], '*const u8'), ("std::rc::Rc<u32>", ['std::rc::Rc::new(4u32)'], '*const u8'),
        ('NonZero<u8>', ['NonZero::<u8>::new(1).unwrap()', 'NonZero::<u8>::new(255).unwrap()'], 'u8'), ('NonZero<i32>', ['NonZero::<i32>::new(-1).unwrap()', 'NonZero::<i32>::new(1 << 16).unwrap()'], 'u32'), ('NonZero<u64>', ['NonZero::<u64>::new(1 << 32).unwrap()', 'NonZero::<u64>::new(1).unwrap()'], 'u64'),
        ('bool', ['true', 'false'], 'u8'), ('char', ["'a'", "'\\0'", "'\\u{10ffff}'"], 'u32'), ('C2', ['C2::A', 'C2::B'], 'u8'), ('CU', ['CU::A', 'CU::C'], 'u8'), ('std::cmp::Ordering', ['std::cmp::Ordering::Less', 'std::cmp::Ordering::Greater'], 'u8')]
    # name, `Some` around X, `None`, how both are told apart, more bodies
    W = [('Option<@>', 'Some(X)', 'None', 'Some(_)'), ('Option<Sn<@>>', 'Some(Sn(X))', 'None', 'Some(_)'), ('Sn<Option<@>>', 'Sn(Some(X))', 'Sn(None)', 'Sn(Some(_))'), ('St<Option<@>>', 'St((), Some(X))', 'St((), None)', 'St(_, Some(_))'), ('Result<@, ()>', 'Ok(X)', 'Err(())', 'Ok(_)'), ('En<@>', 'En::A(X)', 'En::N', 'En::A(_)'), ('Option<St<@>>', 'Some(St((), X))', 'None', 'Some(_)'), ('Sn<Sn<En<@>>>', 'Sn(Sn(En::A(X)))', 'Sn(Sn(En::N))', 'Sn(Sn(En::A(_)))')]
    PRE = """struct Sn<T>(T); #[repr(transparent)] struct St<T>((), T); enum En<T> { N, A(T) }
#[repr(C)] union Uw<T, R: Copy> { v: ManuallyDrop<T>, r: R }
#[inline] fn raw<T, R: Copy>(v: T) -> R { unsafe { Uw { v: ManuallyDrop::new(v) }.r } }
fn peek<T, R: Copy>(v: &T) -> R { unsafe { std::mem::transmute_copy(v) } }
fn same<T>(t: T) -> T { t }
fn back<T, R: Copy>(r: R) -> T { unsafe { ManuallyDrop::into_inner(Uw { r }.v) } }
struct Ho<T> { n: u32, w: T } impl<T> Ho<T> { fn at(&self) -> &T { &self.w } fn swap(&mut self, t: T) -> T { self.n += 1; std::mem::replace(&mut self.w, t) } }
fn dup<T>(t: &T) -> T { unsafe { std::ptr::read(t) } }
"""
    def __init__(s, seed): s.r = random.Random(seed)
    def program(s, _):
        r = s.r; o, b = [PRE, s.PRE], []
        for i in range(24):
            (t, vals, R), (w, some, none, pat) = r.choice(s.B), r.choice(s.W); w = w.replace('@', t); ptr = R[0] == '*'; val = lambda: some.replace('X', r.choice(vals)) if r.random() < .6 else none
            # Nothing is dropped twice: what `dup` makes is forgotten.
            o.append(f'type W{i} = {w}; fn n{i}() -> W{i} {{ {none} }} fn is{i}(w: &W{i}) -> bool {{ matches!(w, {pat}) }}\nfn take{i}(w: &mut W{i}) -> W{i} {{ std::mem::replace(w, {none}) }} {r.choice(["", "#[inline(never)]"])} fn pick{i}(c: bool, a: W{i}, b: W{i}) -> W{i} {{ if c {{ std::mem::forget(b); a }} else {{ std::mem::forget(a); b }} }}')
            def make(d=2):
                x = r.choice(['v', 'v', 'take', 'pick', 'same', 'new', 'back', 'swap', 'none', 'at']) if d else r.choice(['v', 'none'])
                return {'v': lambda: 'dup(&v)', 'none': lambda: f'n{i}()', 'take': lambda: f'take{i}(&mut v)', 'pick': lambda: f'pick{i}(k & {r.choice([1, 2, 4])} == 0, {make(d - 1)}, {make(d - 1)})', 'same': lambda: f'same::<W{i}>({make(d - 1)})', 'new': lambda: val() if 'Box' not in t and 'Rc' not in t else 'dup(&v)',
                    'back': lambda: f'back::<W{i}, usize>(raw::<W{i}, usize>({make(d - 1)}))' if ptr and wide is False else f'same::<W{i}>({make(d - 1)})', 'swap': lambda: f'{{ let t: W{i} = {make(d - 1)}; ho.swap(t) }}', 'at': lambda: 'dup(ho.at())'}[x]()
            wide = 'str' in t or '[' in t or 'dyn' in t; n = 0
            def test(x):
                # `x`: the word as `R`.
                if ptr: return r.choice([f'{x}.is_null()', f'{x} == std::ptr::null()', f'!{x}.is_null()', f'{x} as usize == 0', f'{x} as usize != 0', f'({x} as usize) < 1', f'std::ptr::null() != {x}'])
                return r.choice([f'{x} == 0', f'{x} != 0', f'{x} == 1', f'{x} > 2', f'matches!({x}, 1 | 2)'])
            def stmt(d):
                nonlocal n
                c = r.choice(['word', 'word', 'word', 'both', 'set', 'if', 'loop', 'is', 'tell']); n += 1; a = f'a{n}'
                if c == 'word': return f'{{ let {a}: {R} = raw::<W{i}, _>({make()}); if {test(a)} {{ h = mix(h, {n}); }} {tell(a)} }}'
                if c == 'both': m = f'let {a} = ManuallyDrop::<W{i}>::new({make()});'; l = [f'if is{i}(&{a}) {{ h = mix(h, {n}); {stmt(d - 1) if d else ""} }}', f'if {test(f"peek::<_, {R}>(&*{a})")} {{ h = mix(h, 77); }}', f'let q: {R} = raw(dup(&*{a})); {tell("q")}']; r.shuffle(l); return f'{{ {m} {" ".join(l[:r.randint(2, 3)])} }}'
                if c == 'set': return r.choice([f'{{ let t: W{i} = {make()}; std::mem::forget(std::mem::replace(&mut v, t)); }}', f'{{ let t: W{i} = {make()}; std::mem::forget(ho.swap(t)); }}'])
                if c == 'if' and d: return f'if k & {r.choice([1, 2, 4])} != 0 {{ {stmt(d - 1)} }} else {{ {stmt(d - 1)} }}'
                if c == 'loop' and d: return f'for j in 0..{r.randint(1, 4)}u32 {{ h = mix(h, j as u64); {stmt(d - 1)} {stmt(d - 1)} }}'
                if c == 'is': return f'if is{i}(&ManuallyDrop::new({make()})) {{ h = mix(h, {n}); }}'
                return f'{{ let {a}: {R} = raw::<W{i}, _>({make()}); {tell(a)} }}'
            def tell(a):
                if not ptr: return f'h = mix(h, {a} as u64);'
                return f'if !{a}.is_null() {{ h = mix(h, unsafe {{ *{a} }} as u64); }}' if R == '*const u32' else f'h = mix(h, {a}.is_null() as u64);'
            body = ' '.join(stmt(2) for _ in range(r.randint(2, 6)))
            o.append(f'#[inline(never)] fn t{i}(mut v: W{i}, w: W{i}, k: u32) -> u64 {{ let mut h = 1u64; let mut ho = Ho {{ n: 0, w }}; {body} let l: {R} = raw(v); {tell("l")} std::mem::forget(ho); h }}')
            b.append(' '.join(f'out(t{i}({val()}, {val()}, {k}));' for k in range(8)) + ' nl();')
        return '\n'.join(o) + '\nfn main() { ' + '\n '.join(b) + ' }\n'
def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument('--cc', required=True); a.add_argument('-n', type=int, default=20); a.add_argument('-s', type=int, default=0); a.add_argument('-j', type=int, default=3); a.add_argument('--tmp'); a.add_argument('--keep', action='store_true'); a.add_argument('--sizes', action='store_true'); a.add_argument('--words', action='store_true'); a.add_argument('-t'); a.add_argument('--simd', action='store_true')
    a = a.parse_args(); tmp = a.tmp or tempfile.mkdtemp(); os.makedirs(tmp, exist_ok=True)
    tg, wt = ['--target', a.t] if a.t else [], ['wasmtime', 'run'] if a.t and 'wasm' in a.t else []
    env = dict(os.environ, RUSTC_BOOTSTRAP='1') if a.simd else None
    def run(cmd): p = subprocess.run(env=env, args=['bash', '-c', 'ulimit -t 60; exec "$@"', 'x'] + cmd, capture_output=True, text=True, errors='replace'); return p.returncode, p.stdout, p.stderr
    def one(seed):
        f = f'{tmp}/l{seed}'; g = Words(seed) if a.words else Gen(seed, a.simd); src = g.program(a.sizes); open(f + '.rs', 'w').write(src)
        c, _, e = run(['rustc', '--edition', '2021', '-A', 'warnings', '-A', 'arithmetic_overflow', '-C', 'debuginfo=0'] + tg + [f + '.rs', '-o', f + '.r'])
        if c: return seed, 'rustc: ' + next((l for l in e.splitlines() if l.startswith('error')), '?')
        c, _, e = run([a.cc] + tg + [f + '.rs', '-o', f + '.d'])
        if c: return seed, 'does not compile: ' + ' '.join(e.split('\n')[:2])[:300]
        x, y = run(wt + [f + '.r']), run(wt + [f + '.d'])
        if x[:2] == y[:2]:
            if not a.keep: [os.remove(f + z) for z in ('.rs', '.r', '.d')]
            return seed, None
        for p, q in zip(x[1].splitlines(), y[1].splitlines()):
            if p != q: i = int(p.split()[0]) if p.split() and p.split()[0].isdigit() else -1; return seed, f'differs: rustc {p} | {q}'
        return seed, f'differs: exit {x[0]} | {y[0]}, {len(x[1])} | {len(y[1])} bytes'
    bad = 0
    with ThreadPoolExecutor(a.j) as ex:
        for seed, e in ex.map(one, range(a.s, a.s + a.n)):
            if e: bad += 1; print(f'{seed}: {e}', flush=True)
    print(f'{a.n - bad} of {a.n} programs agree; {tmp}'); sys.exit(bad != 0)
main()
