#!/usr/bin/env python3
"""vecgen.py [LINES] [SEED] : a program that is full of values with a drop: `Vec` in fields, parameters and results, trees of `Box`, text in
`Vec<u8>`, moves on some ways only, `?`, closures, loops with early exits. For timing the compiler (target/bench/v100.rs is 100000 0); it runs, too."""
import random, sys
HEAD = '''// Made by tools/vecgen.py.
extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: u64) { if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Bad { Empty, Long(usize) }
pub fn text(b: &mut Vec<u8>, s: &str) { b.extend_from_slice(s.as_bytes()); }
pub fn digits(b: &mut Vec<u8>, mut n: u64) { let i = b.len(); loop { b.push(b'0' + (n % 10) as u8); n /= 10; if n == 0 { break; } } b[i..].reverse(); }
pub fn sum(b: &[u8]) -> u64 { let mut n = 7u64; for x in b { n = n.wrapping_mul(31).wrapping_add(*x as u64); } n }
'''
W = 'node item part leaf span line word name mark step frame block scope entry field cell row queue stack graph edge token cursor patch chunk page slot track group shape'.split()
class G:
    def __init__(s, r): s.r = r; s.k = 0
    def w(s): s.k += 1; return f'{s.r.choice(W)}_{s.k}'
    def n(s, a=1, b=99): return s.r.randint(a, b)
    def stmts(s, d, ind, u):
        """Statements over `out: Vec<u8>`, `v: Vec<u32>`, `n: u64`, `self` of the struct `u`."""
        r = s.r; o = []; p = '    ' * ind
        for _ in range(r.randint(2, 5)):
            k = r.randrange(16); x = s.w()
            if k == 0: o += [f'let mut {x} = Vec::with_capacity({s.n()});', f'for i in 0..{s.n(2, 9)} {{', f'    {x}.push(n as u32 ^ i * {s.n()});', '}', f'if {x}.len() > {s.n(1, 9)} {{', f'    v = {x};', '}']
            elif k == 1: o += [f'let {x} = v.clone();', f'n = n.wrapping_add({x}.iter().fold({s.n()}u64, |a, b| a.wrapping_mul(3) ^ *b as u64));']
            elif k == 2: o += [f'text(&mut out, "{r.choice(W)} {s.n()}, ");', 'digits(&mut out, n);']
            elif k == 3: o += [f'if let Some({x}) = v.pop() {{', f'    n ^= {x} as u64;', '} else {', f'    v.push({s.n()});', '}']
            elif k == 4 and d > 0: o += [f'if n % {s.n(2, 9)} == {s.n(0, 3)} {{'] + s.stmts(d - 1, 1, u) + ['} else {'] + s.stmts(d - 1, 1, u) + ['}']
            elif k == 5 and d > 0: o += [f'for {x} in v.clone() {{', f'    if {x} as u64 == n {{', '        break;', '    }'] + s.stmts(d - 1, 1, u) + ['}']
            elif k == 6: o += [f'let mut {x} = Box::new(Tree {{ key: n as u32, text: vec![{s.n()}, {s.n()}], kids: Vec::new() }});', f'{x}.kids.push(Box::new(Tree {{ key: {s.n()}, text: v.iter().map(|x| *x as u8).collect(), kids: Vec::new() }}));', f'n = n.wrapping_add({x}.size());']
            elif k == 7: o += [f'let {x} = match v.first() {{', f'    Some(a) if *a > {s.n()} => vec![*a; {s.n(1, 5)}],', f'    Some(a) => vec![*a, {s.n()}],', '    None => Vec::new(),', '};', f'v.extend({x});']
            elif k == 8: o += [f'let {x} = |a: u32| v.iter().filter(|b| **b > a).count() as u64;', f'n += {x}({s.n()}) + {x}({s.n()});']
            elif k == 9: o += [f'self.list.push(({s.n()}, out.clone()));', f'if self.list.len() > {s.n(1, 5)} {{', f'    let ({x}, b) = self.list.remove(0);', f'    n = n.wrapping_add(sum(&b)) ^ {x} as u64;', '}']
            elif k == 10: o += [f'let {x} = std::mem::take(&mut self.buf);', f'n ^= sum(&{x});', f'if n & {s.n(1, 7)} == 0 {{', f'    self.buf = {x};', '}']
            elif k == 11: o += [f'v.sort_by_key(|x| x ^ {s.n()});', 'v.dedup();', f'v.truncate({s.n(3, 20)});']
            elif k == 12: o += [f'if out.len() > {s.n(50, 400)} {{', f'    return Err(Bad::Long(out.len()));', '}']
            elif k == 13: o += [f'let {x} = check(out, {s.n(100, 900)})?;', f'out = {x};']
            elif k == 14: o += [f'self.tree = match self.tree.take() {{', f'    Some(t) if t.key > {s.n()} => Some(t),', f'    Some(t) => Some(Box::new(Tree {{ key: n as u32 % 50, text: t.text, kids: Vec::new() }})),', f'    None => Some(Box::new(Tree {{ key: {s.n()}, text: out.clone(), kids: Vec::new() }})),', '};']
            else: o += [f'n = n.rotate_left({s.n(1, 30)}).wrapping_mul({s.n()}) + v.len() as u64;']
        return [p + x for x in o]
def main():
    lines = int(sys.argv[1]) if len(sys.argv) > 1 else 100000; r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 0)
    out = [HEAD]; n = 0; m = 0; g = G(r)
    while n < lines:
        l = [f'mod m{m} {{', '    use super::*;', '    #[derive(Clone, Default)]', '    pub struct Tree { pub key: u32, pub text: Vec<u8>, pub kids: Vec<Box<Tree>> }', '    impl Tree {', '        pub fn size(&self) -> u64 {', '            let mut n = self.text.len() as u64 + self.key as u64;', '            for k in &self.kids {', '                n += k.size();', '            }', '            n', '        }', '    }',
             '    fn check(b: Vec<u8>, most: usize) -> Result<Vec<u8>, Bad> {', '        if b.is_empty() { Err(Bad::Empty) } else if b.len() > most { Err(Bad::Long(b.len())) } else { Ok(b) }', '    }']
        u = 'S'; l += ['    #[derive(Default)]', '    pub struct S { pub list: Vec<(u32, Vec<u8>)>, pub buf: Vec<u8>, pub tree: Option<Box<Tree>> }', '    impl S {']; fs = []
        for i in range(r.randint(2, 6)):
            f = g.w(); fs.append(f); g.k = 0 if i else g.k
            l += [f'        pub fn f{i}_{f}(&mut self, mut v: Vec<u32>, mut n: u64) -> Result<Vec<u8>, Bad> {{', '            let mut out = Vec::new();', f'            text(&mut out, "{f}");'] + g.stmts(2, 3, u) + ['            digits(&mut out, n);', '            Ok(out)', '        }']
        l += ['    }', '    pub fn run(n: u64) -> u64 {', '        let mut s = S::default();', '        let mut a = n;']
        for i, f in enumerate(fs): l += [f'        match s.f{i}_{f}(vec![1, {g.n()}, n as u32], a) {{', '            Ok(b) => a = a.wrapping_mul(33) ^ sum(&b),', '            Err(e) => a += if e == Bad::Empty { 1 } else { 2 },', '        }']
        l += ['        a', '    }', '}']; out += l; n += len(l); m += 1
    out += ['fn main() {', '    let mut a = 1u64;'] + [f'    a = a.rotate_left(5) ^ m{i}::run(a);' for i in range(m)] + ['    num(a);', '}']
    print('\n'.join(out))
main()
