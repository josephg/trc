#!/usr/bin/env python3
"""derivecost.py COMPILER [N]: what a derived impl costs to compile: made as IR when something calls it (the prototype of docs/design/core.md) or written
out as `derive` macros do, used or not. Instructions (macOS `time -l`), one thread."""
import subprocess, sys, re, tempfile, os
D = sys.argv[1]; N = int(sys.argv[2]) if len(sys.argv) > 2 else 2000
F = [('a', 'u32'), ('b', 'u64'), ('c', 'Option<u8>'), ('d', 'P')]
T = {
 'PartialEq': lambda n: f"impl core::cmp::PartialEq for {n} {{ #[inline] fn eq(&self, other: &{n}) -> bool {{ " + ' && '.join(f'self.{f} == other.{f}' for f, _ in F) + ' } }',
 'Eq': lambda n: f"impl core::cmp::Eq for {n} {{}}",
 'PartialOrd': lambda n: f"impl core::cmp::PartialOrd for {n} {{ #[inline] fn partial_cmp(&self, other: &{n}) -> core::option::Option<core::cmp::Ordering> {{ " + ''.join(f'match core::cmp::PartialOrd::partial_cmp(&self.{f}, &other.{f}) {{ core::option::Option::Some(core::cmp::Ordering::Equal) => ' for f, _ in F[:-1]) + f'core::cmp::PartialOrd::partial_cmp(&self.{F[-1][0]}, &other.{F[-1][0]})' + ', cmp => cmp }' * (len(F) - 1) + ' } }',
 'Ord': lambda n: f"impl core::cmp::Ord for {n} {{ #[inline] fn cmp(&self, other: &{n}) -> core::cmp::Ordering {{ " + ''.join(f'match core::cmp::Ord::cmp(&self.{f}, &other.{f}) {{ core::cmp::Ordering::Equal => ' for f, _ in F[:-1]) + f'core::cmp::Ord::cmp(&self.{F[-1][0]}, &other.{F[-1][0]})' + ', cmp => cmp }' * (len(F) - 1) + ' } }',
 'Hash': lambda n: f"impl core::hash::Hash for {n} {{ #[inline] fn hash<__H: core::hash::Hasher>(&self, state: &mut __H) {{ " + '; '.join(f'core::hash::Hash::hash(&self.{f}, state)' for f, _ in F) + ' } }',
 'Default': lambda n: f"impl core::default::Default for {n} {{ #[inline] fn default() -> {n} {{ {n} {{ " + ', '.join(f'{f}: core::default::Default::default()' for f, _ in F) + ' } } }',
}
NEED = {'Eq': ['PartialEq'], 'PartialOrd': ['PartialEq'], 'Ord': ['PartialEq', 'Eq', 'PartialOrd']}
USE = {'PartialEq': 'n += (a == b) as u64;', 'PartialOrd': 'n += a.partial_cmp(&b).is_some() as u64;', 'Ord': 'n += (a.cmp(&b) == std::cmp::Ordering::Less) as u64;', 'Hash': 'a.hash(&mut h);', 'Default': 'n += {}::default().b;', 'Eq': ''}
HEAD = '''use std::hash::{Hash, Hasher};
struct H(u64); impl Hasher for H { fn finish(&self) -> u64 { self.0 } fn write(&mut self, b: &[u8]) { self.0 += b.len() as u64; } }
#[derive(PartialEq, Eq, PartialOrd, Ord, Hash, Default)] pub struct P { x: u32, y: u32 }
'''
def prog(ders, how, use):
    s = HEAD
    for i in range(N):
        n = f'S{i}'
        if how == 'ir' and ders: s += f"#[derive({', '.join(ders)})]\n"
        s += f"pub struct {n} {{ " + ', '.join(f'{f}: {t}' for f, t in F) + ' }\n'
        if how == 'text': s += '\n'.join(T[d](n) for d in ders) + '\n'
        s += f"pub fn f{i}(a: {n}, b: {n}, mut n: u64) -> u64 {{ let mut h = H(0); " + (USE[use].replace('{}', n) if use else '') + ' n + h.0 }\n'
    return s + 'fn main() {}\n'
def cost(s):
    d = tempfile.mkdtemp(); p = d + '/a.rs'; open(p, 'w').write(s); r = []
    for _ in range(3):
        o = subprocess.run(['/usr/bin/time', '-l', D, '--core', p, '-o', d + '/a', '-j', '1'], capture_output=True, text=True, timeout=20)
        if o.returncode: sys.exit(o.stderr[:300])
        r.append(int(re.search(r'(\d+)\s+instructions', o.stderr)[1]))
    m = min(r); subprocess.run(['rm', '-r', d]); return m
print(f"{'':12}{'IR unused':>12}{'text unused':>12}{'IR used':>12}{'text used':>12}   instructions per impl (struct of 4 fields)")
for t in T:
    l = NEED.get(t, []); row = []
    for use in ([None, t] if USE[t] else [None]):
        for how in ('ir', 'text'):
            # the use itself is in both, so `used` is with the call and what it compiles
            row.append((cost(prog(l + [t], how, use)) - cost(prog(l, how, None))) / N)
    print(f'{t:12}' + ''.join(f'{x:12.0f}' for x in row))
