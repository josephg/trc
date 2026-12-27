#!/usr/bin/env python3
"""ptrfuzz.py --cc COMPILER [-n PROGRAMS] [-s SEED] [-j JOBS] [-t TARGET] [--tmp DIR] [-O]
Raw pointers, references, packed structs and transmuted enums, of all alignments, in fns, closures in closures and generic and inline fns. Most programs are right: no check may stop them, and
they print what they print with rustc. One in four ends with one bad pointer: the message has to be that of rustc, but for the address.
-O: ours with -O, half of them with -C debug-assertions=on as well. A compiler without debug assertions gets no bad pointers. For wasm32-wasip1 programs run with wasmtime."""
import argparse, os, random, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import rustversion  # rustc of the version that we follow
ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
ap.add_argument('--cc', required=True); ap.add_argument('-t'); ap.add_argument('--tmp'); ap.add_argument('-O', action='store_true')
for x, d in ('n', 20), ('s', 1), ('j', 4): ap.add_argument('-' + x, type=int, default=d)
a = ap.parse_args()
# Type: how a value is written.
TYPES = {'u8': '{}u8', 'u16': '{}u16', 'u32': '{}u32', 'u64': '{}u64', 'u128': '{}u128', 'A16': 'A16({})', 'A32': 'A32({})', 'S': 'S {{ a: {}, b: 7, c: 9 }}', 'K': 'K {{ a: 3, b: {}, c: 5 }}', '[u32; 3]': '[{}, 4, 6]',
         '(u8, u64)': '({}, 2)', 'E': 'E::V{0:.0}B', '()': '()'}
FIELDS = {'S': [('a', 'u8'), ('b', 'u64'), ('c', 'u16')], 'K': [('a', 'u8'), ('b', 'u32'), ('c', 'u64')], 'A16': [('0', 'u8')], 'A32': [('0', 'u16')], '(u8, u64)': [('0', 'u8'), ('1', 'u64')]}
ALIGN = {'u16': 2, 'u32': 4, 'u64': 8, 'A16': 16, 'A32': 32, 'S': 8, '[u32; 3]': 4, '(u8, u64)': 8}
HEAD = """use std::hint::black_box as bb;
#[derive(Clone, Copy)] #[repr(align(16))] struct A16(u8); #[derive(Clone, Copy)] #[repr(align(32))] struct A32(u16);
#[derive(Clone, Copy)] struct S { a: u8, b: u64, c: u16 } #[derive(Clone, Copy)] #[repr(packed)] struct K { a: u8, b: u32, c: u64 }
#[derive(Clone, Copy)] #[repr(u8)] enum E { VB = 1, WB = 2, XB = 4 }
trait H: Copy { fn h(self) -> u64; }
macro_rules! h { ($($t:ty: $s:ident $e:expr;)*) => { $(impl H for $t { #[inline] fn h(self) -> u64 { let $s = self; $e } })* } }
h! { u8: s s as u64; u16: s s as u64; u32: s s as u64; u64: s s; u128: s s as u64; A16: s s.0 as u64; A32: s s.0 as u64; S: s s.a as u64 ^ s.b ^ s.c as u64; K: s s.a as u64 ^ s.b as u64 ^ { s.c };
  [u32; 3]: s (s[0] ^ s[1] ^ s[2]) as u64; (u8, u64): s s.0 as u64 ^ s.1; E: s s as u64; (): _s 1; }
#[inline] fn rd<T: H>(p: *const T) -> u64 { unsafe { *p }.h() }
#[inline(always)] fn via<T: H>(p: &*const T) -> u64 { let r = unsafe { &**p }; r.h() }
#[inline(never)] fn far<T: H>(p: *const T, r: &T) -> u64 { (unsafe { *p }).h().wrapping_mul(3) ^ r.h() }
fn later<T: H + 'static>(p: *const T, k: u64) -> impl Fn(u64) -> u64 { move |x| unsafe { (*p).h() } ^ x.wrapping_add(k) }
fn call(f: impl Fn(u64) -> u64, n: u64) -> u64 { f(n) ^ f(n + 1) }
fn slow(f: &dyn Fn(u64) -> u64, n: u64) -> u64 { f(n) }
"""
class Gen:
    def __init__(s, seed): s.r = random.Random(seed); s.n = 0; s.vars = []
    def name(s, c): s.n += 1; return f'{c}{s.n}'
    def val(s, t): return TYPES[t].format('' if t == 'E' else s.r.randint(1, 200)) if t != 'E' else s.r.choice(['E::VB', 'E::WB', 'E::XB', 'unsafe { std::mem::transmute::<u8, E>(bb(4)) }'])
    def have(s, *k): return [v for v in s.vars if v[1] in k]
    def expr(s, d, small=False):
        r = s.r; k = r.random() * (.4 if small else 1); v = r.choice([v for v in s.vars if not small or v[1] != 'clo'] or [None]) if s.vars else None
        if d <= 0 or not v: return f'{r.randint(0, 99)}'
        n, kind, t = v; at = {'val': n, 'ref': f'(*{n})', 'refref': f'(**{n})', 'ptr': f'(*{n})', 'mut': f'(*{n})', 'refptr': f'(**{n})'}.get(kind)
        if kind == 'clo': return f'{n}({s.expr(d - 1)})' if k < .7 else f'call(&{n}, {s.expr(d - 1)})' if k < .85 else f'slow(&{n}, {s.expr(d - 1)})'
        raw = kind in ('ptr', 'mut', 'refptr'); u = (lambda e: f'unsafe {{ {e} }}') if raw else (lambda e: e)
        if k < .2: return f'({u(at)}).h()' if not raw else f'({u(at)}).h()'
        if k < .32 and t in FIELDS: f, ft = r.choice(FIELDS[t]); return f'({u(f"{at}.{f}")}).h()' if t == 'K' or r.random() < .5 else f'{{ let q = {u(f"&{at}.{f}")}; (*q).h() }}'
        if k < .4 and t != 'K': return f'{{ let q = {u(f"&{at}")}; q.h() }}'
        if k < .46: q = s.name('i'); return f'{{ let {q} = {u(f"&raw const {at}")}; rd({q}) ^ {s.expr(d - 1)} }}'
        if k < .52 and kind in ('val', 'ref', 'ptr', 'mut'):
            # A place that is only named may be anywhere, and be of any type; bytes may be read.
            q, w = s.name('i'), {'val': f'&raw const {n}', 'ref': f'({n} as *const {t})'}.get(kind, n); b = r.choice(['u16', 'u64', 'u128', 'A32'])
            return f'{{ let {q} = unsafe {{ &raw const *({w} as *const {b}) }}; ({s.expr(d - 1)}) ^ ({q} as usize == 0) as u64{" ^ " + '(' + u(at) + ').h()' if t != "K" else f" ^ ({u(at)}).h()"} }}'
        if k < .54 and kind == 'ptr': return r.choice([f'rd({n})', f'via(&{n})', f'far({n}, &{s.val(t)})', f'later({n}, 5)({s.expr(d - 1)})'])
        if k < .6 and kind == 'mut': return f'{{ unsafe {{ *{n} = {s.val(t)}; }} {s.expr(d - 1)} }}'
        if k < .75: return f'({s.clo(d - 1)})({s.expr(d - 1)})'
        if k < .82: return f'{{ let mut z = 0u64; for i in 0..{r.randint(1, 3)}u64 {{ z = z.rotate_left(3) ^ {s.expr(d - 1)} ^ i; }} z }}'
        if k < .88: return f'(if bb({r.choice(["true", "false"])}) {{ {s.expr(d - 1)} }} else {{ {s.expr(d - 1)} }})'
        return f'({s.expr(d - 1)} ^ {s.expr(d - 1)})'
    def clo(s, d):
        # Small ones have instructions with the same numbers.
        if s.r.random() < .5: x = s.name('x'); return f'{"move " * (s.r.random() < .5)}|{x}: u64| {s.expr(1, True)} ^ {x}'
        n = len(s.vars); x = s.name('x'); s.vars.append((x, 'val', 'u64')); b = s.block(d, s.r.randint(0, 3)); del s.vars[n:]
        return f'{"move " * (s.r.random() < .5)}|{x}: u64| {b}'
    def block(s, d, k):
        n = len(s.vars); l = [s.stmt(d) for _ in range(k)]; e = s.expr(d); del s.vars[n:]
        return f'{{ {" ".join(l)} {e} }}'
    def stmt(s, d):
        r = s.r; k = r.random(); t = r.choice(list(TYPES)); n = s.name('v')
        def let(kind, e, t=t): s.vars.append((n, kind, t)); return f'let {n}{": " + t if kind == "val" else ""} = {e};'
        old = s.have('val')
        if k < .22 or not old: return let('val', s.val(t))
        if k < .6:
            o, _, t = r.choice(old)
            if k < .32: return let('ref', f'&{o}', t)
            if k < .37: return let('refref', f'&&{o}', t)
            if k < .55: return let('ptr', r.choice([f'&raw const {o}', f'&{o} as *const {t}', f'bb(&raw const {o})', f'std::ptr::from_ref(&{o})']), t)
            m = s.name('m'); return f'let mut {m}: {t} = {s.val(t)}; ' + let('mut', f'&raw mut {m}', t)
        if k < .67 and s.have('ptr'): o, _, t = r.choice(s.have('ptr')); return let('refptr', f'&{o}', t)
        if k < .9 and d > 0: c = s.clo(d - 1); return let('clo', c)
        return let('val', s.expr(d), 'u64')
    def program(s, checked):
        r = s.r; fns = []
        for i in range(r.randint(2, 5)):
            s.vars = []; b = s.block(3, r.randint(4, 12)); fns.append(f'{r.choice(["", "#[inline(never)] ", "#[inline(always)] "])}fn f{i}() -> u64 {b}')
        bad = ''
        if r.random() < .25 and checked:
            t = r.choice([t for t in ALIGN]); o = r.choice(['0', '1']) if ALIGN[t] > 1 else '0'; s.vars = []; n = len(s.vars)
            use = r.choice(['({ *p }).h()', '(*p).h()', '{ let q = &*p; q.h() }', '{ *p = v; 0 }', 'rd(p)'])
            pre = ' '.join(s.stmt(2) for _ in range(r.randint(0, 6)))
            bad = f'    let mut v: {t} = {s.val(t)}; let p = (bb(&raw mut v) as usize {"* 0" if o == "0" else "+ 1"}) as *mut {t}; {pre} let c = |w: u64| unsafe {{ let v: {t} = {s.val(t)}; w ^ {use} }}; println!("{{}}", {r.choice(["c(1)", "call(&c, 1)", "slow(&c, 1)"])});\n'
        return HEAD + '\n'.join(fns) + '\nfn main() {\n' + ''.join(f'    println!("{{:x}}", f{i}());\n' for i in range(len(fns))) + bad + '}\n'
D = a.tmp or tempfile.mkdtemp(); os.makedirs(D, exist_ok=True)
def run(*c):
    try: p = subprocess.run(['sh', '-c', 'ulimit -t 20; exec "$@"', 'sh', *c], capture_output=True, text=True, timeout=90); return p.returncode, p.stdout, p.stderr
    except subprocess.TimeoutExpired: return None, '', ''
def said(e): m = re.search(r'panicked at [^\n]*?(:\d+:\d+):\n([^\n]*)', e); return m and (m[1], re.sub(r'0x\w+$', 'ADDRESS', m[2]))
def checked(opt): return 'debug_assertions' in run(*a.cc.split(), *opt, '--print', 'cfg')[1].split()
OPTS = [['-O'], ['-O', '-C', 'debug-assertions=on']] if a.O else [[]]
CHECKED = [checked(o) for o in OPTS]
def one(seed):
    f = f'{D}/p{seed}'; k = seed % len(OPTS); opt = OPTS[k]; src = Gen(seed).program(CHECKED[k]); open(f + '.rs', 'w').write(src)
    p = run('rustc', '--edition', '2021', '-A', 'warnings', '-A', 'invalid_reference_casting', '-C', 'debug-assertions=on', f + '.rs', '-o', f + '.r')
    if p[0]: return 'rejected', f'{seed}: {p[2][:300]}'
    x = run(f + '.r'); fine = x[0] == 0
    q = run(*a.cc.split(), *opt, *(['--target', a.t] if a.t else []), '--edition', '2021', f + '.rs', '-o', f + '.d')
    if q[0]: return 'REJECTED', f'{seed}: {q[2][:300]}'
    y = run(*(['wasmtime'] if a.t and 'wasm' in a.t else []), f + '.d')
    if x[1] != y[1] or fine != (y[0] == 0) or not fine and said(x[2]) != said(y[2]): return 'DIFF', f'{seed} {" ".join(opt)}: {x[0]} {said(x[2])}, ours {y[0]} {said(y[2]) or y[2][:200]}'
    for e in '.r', '.d', '.rs': os.remove(f + e)
    return 'ok' if fine else 'stopped', ''
with ThreadPoolExecutor(a.j) as ex: res = list(ex.map(one, range(a.s, a.s + a.n)))
count = {}
for k, m in res: count[k] = count.get(k, 0) + 1
for k, m in [x for x in res if x[1] and x[0] != 'rejected'][:10] + [x for x in res if x[0] == 'rejected'][:2]: print(k, m)
print(count); sys.exit(bool(count.keys() - {'ok', 'stopped', 'rejected'}) or not count.get('ok'))
