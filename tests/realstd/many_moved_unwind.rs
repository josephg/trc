// So many values are moved one after the other that what a panic finds is told by flags (`Fx::elab`): it must drop what is still there, once, in the right order.
use std::cell::{Cell, RefCell};
use std::panic::{catch_unwind, AssertUnwindSafe};
thread_local! { static LOG: RefCell<Vec<i32>> = RefCell::new(vec![]); static BAD: Cell<i32> = Cell::new(-1); }
fn at(n: i32) { if BAD.with(|b| b.get()) == n { BAD.with(|b| b.set(-1)); panic!("{n}"); } }
struct D(i32);
impl Drop for D { fn drop(&mut self) { LOG.with(|l| l.borrow_mut().push(self.0)); } }
struct P { x: D, y: D }

/// Makes a pair for each name, then moves them in the same order: of every third the whole, of others one part, and gives every fifth a new value.
macro_rules! all {
    ($c:expr; $($a:ident)*) => {
        let mut n = 0;
        $(let mut $a = P { x: D(n), y: D(1000 + n) }; n += 1; at(n);)*
        $(
            if n % 3 == 0 { drop($a); } else if n % 3 == 1 { drop($a.x); if $c { drop($a.y); } } else { at(n); $a.y = D(2000 + n); }
            n += 1;
            at(n);
        )*
    };
}
fn f(c: bool) { all! { c;
    a0 a1 a2 a3 a4 a5 a6 a7 a8 a9 b0 b1 b2 b3 b4 b5 b6 b7 b8 b9
    c0 c1 c2 c3 c4 c5 c6 c7 c8 c9 d0 d1 d2 d3 d4 d5 d6 d7 d8 d9
    e0 e1 e2 e3 e4 e5 e6 e7 e8 e9 f0 f1 f2 f3 f4 f5 f6 f7 f8 f9
    g0 g1 g2 g3 g4 g5 g6 g7 g8 g9 h0 h1 h2 h3 h4 h5 h6 h7 h8 h9
    j0 j1 j2 j3 j4 j5 j6 j7 j8 j9 k0 k1 k2 k3 k4 k5 k6 k7 k8 k9
    m0 m1 m2 m3 m4 m5 m6 m7 m8 m9 n0 n1 n2 n3 n4 n5 n6 n7 n8 n9
    p0 p1 p2 p3 p4 p5 p6 p7 p8 p9 q0 q1 q2 q3 q4 q5 q6 q7 q8 q9
    r0 r1 r2 r3 r4 r5 r6 r7 r8 r9 s0 s1 s2 s3 s4 s5 s6 s7 s8 s9
} }
const N: i32 = 160;
/// What is dropped if it ends when `n` is `end`.
fn expected(end: i32, c: bool) -> Vec<i32> {
    let mut l = vec![];
    let mut left: Vec<(bool, i32)> = vec![];
    for i in 0..end.min(N) { left.push((true, 1000 + i)); }
    for n in N..end.max(N) {
        let i = n - N;
        let p = &mut left[i as usize];
        if n % 3 == 0 { l.extend([i, p.1]); *p = (false, -1); } else if n % 3 == 1 { l.push(i); p.0 = false; if c { l.push(p.1); p.1 = -1; } } else { l.push(p.1); p.1 = 2000 + n; }
    }
    for (i, p) in left.iter().enumerate().rev() { if p.0 { l.push(i as i32); } if p.1 != -1 { l.push(p.1); } }
    l
}
fn main() {
    std::panic::set_hook(Box::new(|_| ()));
    for c in [false, true] {
        for end in 1..=2 * N {
            BAD.with(|b| b.set(end));
            let r = catch_unwind(AssertUnwindSafe(|| f(c)));
            assert!(r.is_err());
            let got = LOG.with(|l| std::mem::take(&mut *l.borrow_mut()));
            assert_eq!(got, expected(end, c), "{end} {c}");
        }
        f(c);
        assert_eq!(LOG.with(|l| std::mem::take(&mut *l.borrow_mut())), expected(2 * N, c));
    }
    println!("ok");
}
