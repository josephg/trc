#!/usr/bin/env python3
"""runs.py COMPILER[:flags] ..: instructions per round of loops over iterators, `?` and small methods, in the code each compiler makes; `rustc:-O` works too."""
import subprocess, sys, re, tempfile
N = 20_000_000
PRE = '''extern "C" { fn putchar(c: i32) -> i32; }
fn out(mut n: u64) { let mut i = 0; while i < 16 { let d = (n >> 60) as i32; unsafe { putchar(if d < 10 { 48 + d } else { 87 + d }); } n = n << 4; i += 1; } unsafe { putchar(10); } }
#[inline(never)] fn data() -> [u32; 1000] { let mut a = [0; 1000]; let mut i = 0; let mut x = 7u32; while i < 1000 { x = x.wrapping_mul(1103515245).wrapping_add(12345); a[i] = x >> 8 & 0xffff; i += 1; } a }
fn main() { let mut a = data(); let mut s = 0u64; let mut r = 0; while r < %d { s = s.wrapping_add(run(&mut a, r)); r += 1; } out(s); }
''' % (N // 1000)
T = {
'while':     'fn run(a: &mut [u32], r: u64) -> u64 { let mut s = r; let mut i = 0; while i < a.len() { s += a[i] as u64; i += 1; } s }',
'range':     'fn run(a: &mut [u32], r: u64) -> u64 { let mut s = r; for i in 0..a.len() { s += a[i] as u64; } s }',
'iter':      'fn run(a: &mut [u32], r: u64) -> u64 { let mut s = r; for x in a.iter() { s += *x as u64; } s }',
'enumerate': 'fn run(a: &mut [u32], r: u64) -> u64 { let mut s = r; for (i, x) in a.iter().enumerate() { s += *x as u64 ^ i as u64; } s }',
'zip':       'fn run(a: &mut [u32], r: u64) -> u64 { let mut s = r; for (x, y) in a.iter().zip(a[1..].iter()) { s += (*x ^ *y) as u64; } s }',
'chain':     'fn run(a: &mut [u32], r: u64) -> u64 { a.iter().map(|x| *x as u64 + r).filter(|x| *x & 1 == 0).fold(0, |a, x| a + x) }',
'try':       '#[inline] fn get(a: &[u32], i: usize) -> Result<u32, u8> { if i < a.len() { Ok(a[i]) } else { Err(1) } }\n#[inline] fn two(a: &[u32], i: usize) -> Result<u32, u8> { let x = get(a, i)?; let y = get(a, i ^ 1)?; Ok(x + y) }\nfn run(a: &mut [u32], r: u64) -> u64 { let mut s = r; let mut i = 0; while i < 1000 { match two(a, i) { Ok(x) => s += x as u64, Err(_) => s += 1 } i += 1; } s }',
'getter':    'struct S<\'a> { a: &\'a [u32], i: usize }\nimpl<\'a> S<\'a> { #[inline] fn at(&self) -> u32 { self.a[self.i] } #[inline] fn end(&self) -> bool { self.i == self.a.len() } #[inline] fn step(&mut self) { self.i += 1; } }\nfn run(a: &mut [u32], r: u64) -> u64 { let mut c = S { a, i: 0 }; let mut s = r; while !c.end() { s += c.at() as u64; c.step(); } s }',
'cmp':       '#[derive(Clone, Copy, PartialEq, PartialOrd)] struct P { x: u32, y: u32 }\nfn run(a: &mut [u32], r: u64) -> u64 { let mut n = r; let mut i = 1; let mut m = P { x: a[0], y: 0 }; while i < a.len() { let p = P { x: a[i] & 3, y: a[i] }; if p == m { n += 1; } if p > m { n += 2; } m = p; i += 1; } n }',
}
d = tempfile.mkdtemp(); res = {}; outs = {}
for c in sys.argv[1:]:
    prog, _, fl = c.partition(':')
    for t, src in T.items():
        p = f'{d}/{t}.rs'; open(p, 'w').write(PRE + src + '\n')
        r = subprocess.run([prog] + (fl.split() if prog != 'rustc' else ['--edition', '2021', '-A', 'warnings', '-C', 'overflow-checks=on'] + fl.split()) + [p, '-o', d + '/x'], capture_output=True, text=True, timeout=60)
        if r.returncode: res[t, c] = 'fail'; print(t, r.stderr[:200], file=sys.stderr); continue
        o = subprocess.run(['/usr/bin/time', '-l', d + '/x'], capture_output=True, text=True, timeout=60)
        if outs.setdefault(t, o.stdout) != o.stdout or o.returncode: res[t, c] = 'WRONG'; continue
        res[t, c] = f"{int(re.search(r'(\d+)\s+instructions', o.stderr)[1]) / N:.1f}"
print(' ' * 10 + ''.join(f'{(c.split("/")[-1])[-22:]:>24}' for c in sys.argv[1:]))
for t in T: print(f'{t:10}' + ''.join(f'{res[t, c]:>24}' for c in sys.argv[1:]))
subprocess.run(['rm', '-r', d])
