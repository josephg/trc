#!/usr/bin/env python3
"""numfuzz.py COMPILER [-n PROGRAMS] [-s SEED] [-t TARGET] [-j N]
Random arithmetic of all integer and float types, 128-bit ones often: each expression is evaluated by a fn, by a generic fn or closure and as a constant,
with values near the edges. The generator computes along and leaves out what would panic; what is printed must be what rustc's program prints."""
import argparse, math, os, random, re, struct, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import rustversion  # rustc of the version that we follow
ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
ap.add_argument('cc'); ap.add_argument('-n', type=int, default=20); ap.add_argument('-s', type=int, default=1); ap.add_argument('-t', default=''); ap.add_argument('-j', type=int, default=4); a = ap.parse_args()
W = {f'{s}{w}': (w, s == 'i') for w in (8, 16, 32, 64, 128) for s in 'iu'}
if 'wasm' not in a.t: W |= {'usize': (64, False), 'isize': (64, True)}
INTS = list(W); FLS = ['f32', 'f64']
class Bad(Exception): pass
def lim(t): w, s = W[t]; return (-(1 << w - 1), (1 << w - 1) - 1) if s else (0, (1 << w) - 1)
def wrap(v, t): w, s = W[t]; v &= (1 << w) - 1; return v - (1 << w) if s and v >> w - 1 else v
def chk(v, t):
    if not lim(t)[0] <= v <= lim(t)[1]: raise Bad
    return v
def f32(v):
    try: return struct.unpack('<f', struct.pack('<f', v))[0]
    except OverflowError: return math.copysign(math.inf, v)
def tof(v, t):
    """an integer, to nearest, ties to even"""
    if t == 'f64': return float(v)
    n = abs(v); s = max(n.bit_length() - 24, 0); q = n >> s; r = n & (1 << s) - 1; h = 1 << s >> 1
    if s and (r > h or r == h and q & 1): q += 1
    return f32(math.copysign(float(q) * 2.0 ** s, v)) if v else 0.0
def toi(v, t):
    if v != v: return 0
    lo, hi = lim(t); return lo if v <= lo else hi if v >= hi else int(v)
def cast(v, f, t):
    if f in W: return wrap(v, t) if t in W else tof(v, t)
    return toi(v, t) if t in W else f32(v) if t == 'f32' else v
class Gen:
    def __init__(s, r): s.r = r; s.ar = []
    def ty(s): return s.r.choice(['i128', 'u128', 'i128', 'u128', 'f32', 'f64', 'f64'] + INTS)
    def val(s, t):
        r = s.r
        if t in W:
            lo, hi = lim(t); w = W[t][0]; k = r.random()
            v = r.choice([lo, hi, lo + r.randint(0, 3), hi - r.randint(0, 3), r.randint(0, 9), -r.randint(0, 9)]) if k < .35 else (1 << r.randint(0, w - 1)) + r.randint(-2, 2) if k < .6 else r.getrandbits(r.randint(1, w))
            return wrap(-v if r.random() < .2 else v, t)
        k = r.random()
        v = r.choice([0.0, -0.0, 1.0, -1.0, .5, 1.5, 2.5, 1e10, -1e10, 3.0, 0.1]) if k < .3 else math.ldexp(r.random() - .5, r.randint(-30, 130)) if k < .8 else float(r.getrandbits(r.randint(1, 128)) * r.choice([1, -1]))
        return f32(v) if t == 'f32' else v
    def lit(s, v, t, suf):
        if t in W:
            r = s.r.random(); n = abs(v); x = str(n) if r < .5 else hex(n) if r < .9 else bin(n)
            return ('-' if v < 0 else '') + x + (t if suf else '')
        if v != v or math.isinf(v): raise Bad
        x = repr(v); return x + (t if suf else '' if 'e' in x or '.' in x else '.0')
    def leaf(s, t, suf):
        if s.r.random() < .75:
            c = [i for i, (u, _) in enumerate(s.ar) if u == t]
            if not c or len(s.ar) < 6 and s.r.random() < .4: s.ar.append((t, s.val(t))); c = [len(s.ar) - 1]
            i = s.r.choice(c); return f'a{i}', s.ar[i][1], False
        v = s.val(t); x = s.lit(v, t, suf); return (f'({x})' if v < 0 or x[0] == '-' else x), v, not suf
    def ex(s, t, d, suf=False):
        """text, value, whether its type is open; `suf`: it must say its type"""
        r = s.r
        if t == 'bool': d = max(d, 1)
        elif d == 0 or r.random() < .1: return s.leaf(t, suf)
        k = r.random()
        if t == 'bool':
            if k < .75:
                u = s.ty(); x, y, o = s.ex(u, d - 1, True); z, w, _ = s.ex(u, d - 1); op = r.choice(['==', '!=', '<', '>', '<=', '>='])
                return f'({x} {op} {z})', eval('y %s w' % op), False
            x, y, _ = s.ex(t, d - 1); z, w, _ = s.ex(t, d - 1); op = r.choice(['&', '|', '^', '&&', '||']); return f'({x} {op} {z})', {'&': y & w, '|': y | w, '^': y ^ w, '&&': y & w, '||': y | w}[op], False
        if k < .2:
            u = s.ty(); x, y, _ = s.ex(u, d - 1, True); return f'({x} as {t})', cast(y, u, t), False
        if k < .27:
            c, v, _ = s.ex('bool', d - 1); x, y, _ = s.ex(t, d - 1, True); z, w, _ = s.ex(t, d - 1); return f'(if {c} {{ {x} }} else {{ {z} }})', y if v else w, False
        if k < .33 and (t in FLS or W[t][1]):
            x, y, _ = s.ex(t, d - 1, True); return f'(-{x})', -y if t in FLS else chk(-y, t), False
        if t in FLS:
            x, y, _ = s.ex(t, d - 1, True); z, w, _ = s.ex(t, d - 1); op = r.choice('+-*/%')
            try: v = {'+': lambda: y + w, '-': lambda: y - w, '*': lambda: y * w, '/': lambda: y / w, '%': lambda: math.fmod(y, w)}[op]()
            except (ZeroDivisionError, ValueError, OverflowError): raise Bad
            if v != v: raise Bad # the sign of a NaN is not fixed
            return f'({x} {op} {z})', f32(v) if t == 'f32' else v, False
        lw = W[t][0]
        if k < .38: x, y, _ = s.ex(t, d - 1, True); return f'(!{x})', wrap(~y, t), False
        if k < .55:
            u = r.choice(INTS); n = r.randint(0, lw - 1); x, y, _ = s.ex(t, d - 1, True); op = r.choice(['<<', '>>'])
            if r.random() < .5 or n > lim(u)[1]: z = str(n)
            else: z, w, _ = s.ex(u, d - 1, True); n = w & lw - 1; z = f'({z} & {lw - 1})'
            return f'({x} {op} {z})', wrap(y << n, t) if op == '<<' else y >> n, False
        x, y, _ = s.ex(t, d - 1, True); z, w, _ = s.ex(t, d - 1)
        if k < .7: op = r.choice(['add', 'sub', 'mul']); return f'{x}.wrapping_{op}({z})', wrap({'add': y + w, 'sub': y - w, 'mul': y * w}[op], t), False
        op = r.choice(['+', '-', '*', '/', '%', '/', '%', '&', '|', '^'])
        if op in '/%':
            if w == 0: raise Bad
            q = abs(y) // abs(w); q = -q if (y < 0) != (w < 0) else q; chk(q, t); return f'({x} {op} {z})', q if op == '/' else y - q * w, False
        return f'({x} {op} {z})', chk({'+': y + w, '-': y - w, '*': y * w, '&': y & w, '|': y | w, '^': y ^ w}[op], t), False
PRE = '''extern "C" { fn putchar(c: i32) -> i32; }
fn h64(v: u64) { let mut i = 60; loop { let d = (v >> i) as u32 & 15; unsafe { putchar(if d < 10 { 48 + d as i32 } else { 87 + d as i32 }); } if i == 0 { break; } i -= 4; } }
fn pi(v: i128) { h64((v >> 64) as u64); h64(v as u64); }
fn pd(v: f64) { h64(unsafe { *(&v as *const f64 as *const u64) }); }
fn nl(c: i32) { unsafe { putchar(c); } }
fn gen<T>(x: T) -> T { x }'''
def program(seed):
    r = random.Random(seed); o = [PRE]; m = []; n = 0
    while n < 60:
        g = Gen(r); t = g.ty()
        try: x, v, _ = g.ex(t, r.randint(1, 4), True); cs = [g.lit(v, t, False) for t, v in g.ar]
        except (Bad, OverflowError): continue
        p = lambda e: f'pi({e} as i128)' if t in W else f'pd({e} as f64)'
        ps = ', '.join(f'a{i}: {u}' for i, (u, _) in enumerate(g.ar)); names = ', '.join(f'a{i}' for i in range(len(g.ar)))
        o.append(f'fn f{n}({ps}) -> {t} {{ {x} }}')
        k = r.random()
        if k < .4:
            for i, ((u, _), c) in enumerate(zip(g.ar, cs)): o.append(f'const K{n}_{i}: {u} = {c};')
            o.append(f'{r.choice(["const", "static"])} C{n}: {t} = {re.sub(r"[ (!-]a([0-9]+)(?![0-9a-z])", lambda m: m[0][0] + f"K{n}_" + m[1], " " + x)};'); alt = f'C{n}'
        elif k < .7: alt = f'{{ let q = |{ps}| {x}; q({", ".join(cs)}) }}'
        else: alt = '{ ' + ' '.join(f'let a{i}: {u} = gen({c});' for i, ((u, _), c) in enumerate(zip(g.ar, cs))) + f' let v = {x}; v }}'
        m.append(f'    {p(f"f{n}({chr(44).join(cs)})")}; nl(32); {p(alt)}; nl(10);'); n += 1
    return '\n'.join(o) + '\nfn main() {\n' + '\n'.join(m) + '\n}\n'
D = tempfile.mkdtemp()
def one(seed):
    f = f'{D}/{seed}'; open(f + '.rs', 'w').write(program(seed))
    def run(*c): return subprocess.run(['sh', '-c', 'ulimit -t 20; exec "$@"', 'sh', *c], capture_output=True, text=True, timeout=60)
    p, q = run('rustc', '-A', 'warnings', '-A', 'arithmetic_overflow', '-C', 'overflow-checks=on', f + '.rs', '-o', f + '.r'), run(a.cc, f + '.rs', '-o', f + '.d', *(['--target', a.t] if a.t else []))
    if p.returncode or q.returncode: return f'seed {seed}: rustc {p.returncode} {p.stderr[:300]}, {q.returncode} {q.stderr[:300]}'
    x, y = run(f + '.r').stdout.split('\n'), run(*(['wasmtime'] if 'wasm' in a.t else []), f + '.d').stdout.split('\n')
    for i, (u, v) in enumerate(zip(x, y)):
        if u != v: return f'seed {seed}: f{i}: {v}, should be {u}'
    if len(x) != len(y) or len(x) != 61: return f'seed {seed}: {len(x)} and {len(y)} lines'
    for e in ('.rs', '.r', '.d'): os.unlink(f + e)
with ThreadPoolExecutor(a.j) as ex: bad = [x for x in ex.map(one, range(a.s, a.s + a.n)) if x]
for x in bad[:10]: print(x)
print(f'{a.n - len(bad)} programs ok, {len(bad)} bad' + (f' (in {D})' if bad else '')); sys.exit(bool(bad))
