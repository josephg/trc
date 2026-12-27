#!/usr/bin/env python3
"""pmfuzz.py COMPILER [-n N] [-j JOBS] [--seed S] : macros that answer with rubbish. A program that says it is a crate of macros sends frames that are almost right: wrong lengths, numbers of texts and spans that do not
exist, brackets that do not match, texts that are no names or literals, pieces of frames, too much, or it ends or hangs in the middle. The compiler must end within its time, with 0 or an ordinary error, and leave no process."""
import os, re, resource, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor
import rustversion  # rustc of the version that we follow
resource.setrlimit(resource.RLIMIT_CPU, (20, resource.getrlimit(resource.RLIMIT_CPU)[1]))
a = sys.argv[1:]
def opt(n, d):
    if n not in a: return d
    i = a.index(n); v = int(a[i + 1]); del a[i:i + 2]; return v
N, J, S0 = opt('-n', 400), opt('-j', 4), opt('--seed', 1)
cc = os.path.abspath(a[0])
CHILD = r'''
use std::io::{Read, Write};
#[repr(C, align(16))] struct T([u8; 72]);
#[used] static T_: T = T(*b"derust proc-macro 1\nderive D h\nattribute at\nbang b\nbang c\nderive E h i\n\0");
struct R(u64);
impl R { fn n(&mut self, n: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0.wrapping_mul(0x2545F4914F6CDD1D) >> 33) as usize % n.max(1) } }
fn main() {
    let mut r = R(std::env::var("PMF_SEED").unwrap().parse::<u64>().unwrap().wrapping_mul(0x9E3779B97F4A7C15) | 1);
    for _ in 0..20 { r.n(2); }
    let (mut i, mut o, mut known) = (std::io::stdin().lock(), std::io::stdout().lock(), 0usize);
    // So many right answers before that.
    let mut good = if r.n(3) == 0 { 0 } else { r.n(14) };
    loop {
        let mut h = [0u8; 40];
        if i.read_exact(&mut h).is_err() { return; }
        let h: Vec<u32> = h.chunks(4).map(|c| u32::from_ne_bytes(c.try_into().unwrap())).collect();
        let n = (h[5] + h[6]) as usize;
        let mut b = vec![0u8; h[3] as usize * 4 + (h[4] as usize).next_multiple_of(4) + n * 8];
        i.read_exact(&mut b).unwrap();
        known += h[3] as usize;
        // A right answer: what was given, sometimes wrapped in items, and some words of its own.
        let at = b.len() - n * 8;
        let w: Vec<u32> = b[at..].chunks(4).map(|c| u32::from_ne_bytes(c.try_into().unwrap())).collect();
        const TEXT: [&str; 44] = ["fn", "struct", "impl", "x", "mod", "u32", "1", "'a'", "\"t\"", "-1", "1.5", "r#\"x\"#", "", " ", "a b", "0x", "'", "\"", "\"\\", "//", "/*", "/** x */", "/// x", "1 2", "_", "self", "crate", "$crate", "r#fn", "\u{e9}\u{301}", "\u{202e}", "\0", "\n", "0b2", "1u", "1e", "b\"\\xff\"", "b'\u{e9}'", "c\"x\"", "'\\u{110000}'", "99999999999999999999999999999999999999999999", "\"\\u{d800}\"", "macro_rules", "1\"x\""];
        let texts: Vec<&str> = (0..r.n(6)).map(|_| TEXT[r.n(44)]).collect();
        let (mut t, mut s): (Vec<u32>, Vec<u32>) = match r.n(4) { 0 => (vec![], vec![]), _ => (w[..n].to_vec(), w[n..].to_vec()) };
        if good > 0 {
            good -= 1;
            // Nothing for a derive, and what was given for others.
            let from = if h[8] == 0 { n } else { h[5] as usize };
            let f = [0x6d707264, 4, h[2], 0, 0, (n - from) as u32, 0, 0, 0, 0];
            let f: Vec<u8> = f.iter().chain(&w[from..n]).chain(&w[n + from..]).flat_map(|w| w.to_ne_bytes()).collect();
            if o.write_all(&f).is_err() || o.flush().is_err() { return; }
            continue;
        }
        let words = r.n(12);
        for _ in 0..words {
            let k = r.n(7) as u32;
            let x = match k { 0 | 1 | 4 => (known + r.n(texts.len() + 1)).saturating_sub(r.n(2) * r.n(known + 1)) as u32, 2 | 3 => b"=<>!~+-*/%^&|@.,;:#$?'"[r.n(22)] as u32, _ => r.n(4) as u32 };
            let p = r.n(t.len() + 1);
            if k == 5 && r.n(3) > 0 { let q = p + r.n(t.len() - p + 1); t.insert(q, 6 | x << 3); s.insert(q, 0); }
            t.insert(p, k | x << 3); s.insert(p, r.n(n + 8) as u32);
        }
        let kind = [4u32, 4, 4, 4, 4, 4, 4, 5, 6, 7][r.n(10)];
        let bytes: usize = texts.iter().map(|t| t.len()).sum();
        let mut f: Vec<u32> = vec![0x6d707264, kind, h[2], texts.len() as u32, bytes as u32, t.len() as u32, 0, r.n(n + 6) as u32, 0, 0];
        f.extend(texts.iter().map(|t| t.len() as u32));
        let mut x: Vec<u8> = texts.concat().into_bytes(); x.resize(x.len().next_multiple_of(4), 0);
        f.extend(x.chunks(4).map(|c| u32::from_ne_bytes(c.try_into().unwrap())));
        f.extend(&t); f.extend(&s);
        if kind == 4 || kind == 5 { known += texts.len(); } else { known += texts.len(); }
        let bad = r.n(3) == 0;
        if bad { for _ in 0..1 + r.n(3) { let i = if r.n(2) == 0 { r.n(10) } else { r.n(f.len()) }; f[i] = match r.n(6) { 0 => 0, 1 => u32::MAX, 2 => f[i] ^ 1 << r.n(32), 3 => f[i].wrapping_add(1), 4 => f[i].wrapping_sub(1), _ => r.n(1 << 30) as u32 }; } }
        let mut f: Vec<u8> = f.iter().flat_map(|w| w.to_ne_bytes()).collect();
        let how = r.n(40);
        if how == 0 { let n = r.n(f.len()); f.truncate(n); }
        if how == 1 { let n = r.n(200); f.extend((0..n).map(|i| i as u8)); }
        if how == 2 { let n = r.n(f.len()); f[n] ^= 128; }
        if how == 3 { let z = vec![7u8; 1 << 16]; loop { if o.write_all(&z).is_err() { return; } } }
        if o.write_all(&f).is_err() || o.flush().is_err() { return; }
        if how == 0 || how == 4 { return; }
        if how == 5 { loop { std::thread::sleep(std::time::Duration::from_secs(9)); } }
        if how == 6 { std::process::abort(); }
    }
}
'''
USER = '''#[derive(m::D)] struct A { #[h] a: u8, b: (u8, [u8; 3]) }
#[m::at(x, "y")] pub fn f(x: u32) -> u32 { x + 1 }
#[derive(Clone, m::E)] enum E { P(u8), #[i] Q { x: i32 } }
struct T; impl T { #[m::at] fn g(&self) -> u8 { 1 } }
trait Tr { #[m::at] fn h(&self); }
m::b! { struct I { x: u8 } fn made() -> u32 { 4 } }
fn main() { let x = m::c!(1 + 2 * (3)); let y = m::b!({ let z = x; z }); if let m::c!(3) = y {} m::b!(fn inner() {}); #[m::at] fn last() {} }
'''
def one(seed):
    with tempfile.TemporaryDirectory(dir=T) as d:
        open(d + '/a.rs', 'w').write(USER)
        out = open(d + '/out', 'w+b')
        t = time.time()
        p = subprocess.Popen([cc, 'a.rs', '--extern', f'm={T}/m', '-o', 'a', '-j', '48'[seed % 2]], cwd=d, stdin=subprocess.DEVNULL, stdout=out, stderr=out, env=dict(os.environ, PMF_SEED=str(seed), DERUST_MACRO_SECONDS='2'), start_new_session=True)
        try: r = p.wait(45)
        except subprocess.TimeoutExpired: os.killpg(p.pid, 9); p.wait(); r = 'hangs'
        t = time.time() - t
        # Is there still one of its processes?
        left = subprocess.run(['ps', '-axo', 'pgid=,stat='], capture_output=True, text=True).stdout
        left = [l for l in left.splitlines() if l.split()[0] == str(p.pid)]
        if left: os.killpg(p.pid, 9)
        out.seek(0); e = out.read().decode('utf8', 'replace')
        if r not in (0, 1) or 'error: internal' in e or r == 1 and not e.startswith('error'): return seed, f'ends with {r}: {e[:300]}'
        if left: return seed, f'leaves processes: {left}'
        return seed, None, r, re.sub(r'`[^`]*`|\d+', '_', e.split('\n')[0])[:110], t
with tempfile.TemporaryDirectory(prefix='pmfuzz') as T:
    open(T + '/m.rs', 'w').write(CHILD)
    subprocess.run(['rustc', '-O', '--edition', '2021', 'm.rs', '-o', 'm'], cwd=T, check=True)
    with ThreadPoolExecutor(J) as p: l = list(p.map(one, range(S0, S0 + N)))
    bad, kinds = [x for x in l if x[1]], {}
    for x in l:
        if not x[1]: kinds[x[3] if x[2] else 'accepted'] = kinds.get(x[3] if x[2] else 'accepted', 0) + 1
    for x in bad[:10]: print('BAD seed', x[0], x[1])
    for k, n in sorted(kinds.items(), key=lambda x: -x[1])[:25]: print(f'{n:5} {k}')
    print(f'macros that send rubbish: {len(bad)} bad of {N}, at most {max([x[4] for x in l if not x[1]] or [0]):.1f} s')
sys.exit(bool(bad))
