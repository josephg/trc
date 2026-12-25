#!/usr/bin/env python3
"""litfuzz.py COMPILER [-n PROGRAMS] [-s SEED] [-j JOBS]
Float literals, 2000 in each program: random ones, and those exactly between two floats or a digit beside that, in all forms. The bits must be the
ones that rustc gives; `COMPILER` must make programs for this machine."""
import argparse, os, random, struct, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from decimal import Decimal, getcontext
import rustversion  # rustc of the version that we follow
getcontext().prec = 1200
ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
ap.add_argument('cc'); ap.add_argument('-n', type=int, default=20); ap.add_argument('-s', type=int, default=1); ap.add_argument('-j', type=int, default=4); a = ap.parse_args()
def of(b, w): return struct.unpack('<d', struct.pack('<Q', b))[0] if w == 64 else struct.unpack('<f', struct.pack('<I', b))[0]
def form(r, neg, digits, exp):
    """digits * 10^exp"""
    s = str(digits)
    k = r.randint(0, 3)
    if k == 0 and -340 < exp <= 0 and len(s) < 1100: # plain
        s = s.rjust(1 - exp, '0'); s = s[:len(s) + exp] + '.' + s[len(s) + exp:]
        if s[-1] == '.': s += '0'
    elif k == 1: s = f'{s}{r.choice("eE")}{exp}'
    else: c = r.randint(1, len(s)); e = exp + len(s) - c; s = f'{s[:c]}.{s[c:] or "0"}{r.choice("eE")}{r.choice(["", "+"]) if e >= 0 else ""}{e}'
    if r.random() < .2: i = r.randint(1, len(s)); s = s if not s[i - 1].isdigit() else s[:i] + '_' + s[i:]
    return s
def lit(r):
    w = r.choice([32, 64]); m, eb = (23, 8) if w == 32 else (52, 11)
    x = r.random()
    if x < .3: return w, form(r, 0, r.getrandbits(r.choice([4, 20, 64, 70, 200])), r.randint(-50, 40) if w == 32 else r.randint(-345, 310) if x < .2 else r.randint(-30, 30))
    b = r.getrandbits(w - 1) if r.random() < .7 else r.choice([r.getrandbits(m), r.randint(0, 40), ((1 << eb) - 1 << m) - 1 - r.randint(0, 3), r.randint(1, 3) << m, (r.randint(0, (1 << eb) - 2) << m) - 1 & (1 << w - 1) - 1])
    if b >> m == (1 << eb) - 1: b -= 1 << m
    bias = (1 << eb - 1) - 1 + m
    f = lambda b: (lambda e, f: Decimal(f + (1 << m if e else 0)) * Decimal(2) ** (max(e, 1) - bias))(b >> m, b & (1 << m) - 1)
    v = (f(b) + f(b + 1)) / 2 if x < .85 else f(b)
    _, d, e = v.as_tuple(); d = int(''.join(map(str, d)))
    y = r.random()
    if y < .5 and d: z = r.choice([0, 1, 5, 40]); d = d * 10 ** z + (r.choice([-1, 1]) if z else r.choice([-1, 0, 1])); e -= z
    elif y < .6 and len(str(d)) > 17: c = len(str(d)) - r.choice([17, 18, 19, 20]); c = max(c, 0); d = d // 10 ** c + r.randint(0, 1); e += c
    return w, form(r, 0, d, e)
D = tempfile.mkdtemp()
def one(seed):
    r, o = random.Random(seed), ['extern "C" { fn putchar(c: i32) -> i32; }\nfn hex(v: u64) { let mut i = 60; loop { let d = (v >> i) as u32 & 15; unsafe { putchar(if d < 10 { 48 + d as i32 } else { 87 + d as i32 }); } if i == 0 { break; } i -= 4; } unsafe { putchar(10); } }']
    l = [lit(r) for _ in range(2000)]
    for w in (32, 64): x = [t for q, t in l if q == w]; o.append(f'static F{w}: [f{w}; {len(x)}] = [{", ".join(x)}];')
    o.append('fn main() { let mut i = 0; while i < F32.len() { hex(unsafe { *(&F32[i] as *const f32 as *const u32) } as u64); i += 1; } i = 0; while i < F64.len() { hex(unsafe { *(&F64[i] as *const f64 as *const u64) }); i += 1; } }')
    f = f'{D}/{seed}'; open(f + '.rs', 'w').write('\n'.join(o))
    def run(*c): return subprocess.run(['sh', '-c', 'ulimit -t 20; exec "$@"', 'sh', *c], capture_output=True, text=True, timeout=60)
    p, q = run('rustc', '-A', 'warnings', '-A', 'overflowing_literals', f + '.rs', '-o', f + '.r'), run(a.cc, '-A', 'overflowing_literals', f + '.rs', '-o', f + '.d')
    if p.returncode or q.returncode: return f'seed {seed}: rustc {p.returncode} {p.stderr[:300]}, {q.returncode} {q.stderr[:300]}'
    x, y = run(f + '.r').stdout.split(), run(f + '.d').stdout.split()
    s = [t for w in (32, 64) for q, t in l if q == w]
    for u, v, t in zip(x, y, s):
        if u != v: return f'seed {seed}: {t}: {v}, should be {u}'
    return None if len(x) == len(y) == 2000 else f'seed {seed}: {len(x)} and {len(y)} lines'
with ThreadPoolExecutor(a.j) as ex: bad = [x for x in ex.map(one, range(a.s, a.s + a.n)) if x]
for x in bad[:10]: print(x)
print(f'{2000 * (a.n - len(bad))} literals ok, {len(bad)} programs bad (in {D})' if bad else f'{2000 * a.n} literals ok'); sys.exit(bool(bad))
