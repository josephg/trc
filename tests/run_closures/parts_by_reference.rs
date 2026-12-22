// References to a part of a captured variable: the part and the whole must be one capture, and no more than the part is captured.
extern "C" { fn putchar(c: i32) -> i32; }
fn w(c: u8) { unsafe { putchar(c as i32); } }
fn num(n: i32) { if n >= 10 { digits(n / 10); } w(48 + (n % 10) as u8); w(b' '); }
fn digits(n: i32) { if n >= 10 { digits(n / 10); } w(48 + (n % 10) as u8); }
#[derive(Clone, Copy)]
struct C(i32, i32);
impl C { fn inc(&mut self) { self.0 += 1; } }
struct P { a: C, b: C }
enum Opt<T> { None, Some(T) }
impl P { fn inc(&mut self) { self.b.0 += self.a.1; } fn g(&self) -> i32 { self.b.0 } }
struct S { n: i32, p: P, z: C, k: Opt<P> }
fn mk(n: i32) -> P { P { a: C(n, 1), b: C(n + 1, 1) } }
fn t0() { let mut v = Opt::Some(mk(10)); let mut s = S { n: 3, p: mk(20), z: C(30, 0), k: Opt::Some(mk(40)) }; let mut t = (1, mk(50), C(60, 1)); let mut f = move || { if let Opt::Some(r) = &mut v { r.inc(); } if let Opt::Some(P { b, .. }) = &v { num(b.0); } }; f(); f(); }
fn t1() { let mut v = Opt::Some(mk(10)); let mut s = S { n: 3, p: mk(20), z: C(30, 0), k: Opt::Some(mk(40)) }; let mut t = (1, mk(50), C(60, 1)); let mut f = move || { if let Opt::Some(r) = &mut v { r.inc(); } if let Opt::Some(r) = &v { num(r.g()); } let w = &v; if let Opt::Some(q) = w { num(q.b.0); } }; f(); f(); }
fn t2() { let mut v = Opt::Some(mk(10)); let mut s = S { n: 3, p: mk(20), z: C(30, 0), k: Opt::Some(mk(40)) }; let mut t = (1, mk(50), C(60, 1)); let mut f = move || { { let r = &mut s.p; r.inc(); } num(s.p.b.0); num(s.z.0); }; f(); f(); }
fn t3() { let mut v = Opt::Some(mk(10)); let mut s = S { n: 3, p: mk(20), z: C(30, 0), k: Opt::Some(mk(40)) }; let mut t = (1, mk(50), C(60, 1)); let mut f = move || { { let r = &mut s.p; r.inc(); r.b.inc(); } num(s.p.b.0); let q = &s; num(q.p.b.0); }; f(); f();  }
fn t4() { let mut v = Opt::Some(mk(10)); let mut s = S { n: 3, p: mk(20), z: C(30, 0), k: Opt::Some(mk(40)) }; let mut t = (1, mk(50), C(60, 1)); let mut f = move || { { let r = &mut s.p.b; r.inc(); } num(s.p.g()); }; f(); f(); num(s.z.0); num(s.n); }
fn t5() { let mut v = Opt::Some(mk(10)); let mut s = S { n: 3, p: mk(20), z: C(30, 0), k: Opt::Some(mk(40)) }; let mut t = (1, mk(50), C(60, 1)); let mut f = move || { { let r = &mut t.1; r.inc(); } num(t.1.b.0); let q = &mut t; q.1.inc(); num(t.1.g()); }; f(); f(); }
fn t6() { let mut v = Opt::Some(mk(10)); let mut s = S { n: 3, p: mk(20), z: C(30, 0), k: Opt::Some(mk(40)) }; let mut t = (1, mk(50), C(60, 1)); let mut f = || { { let r = &mut t.1; r.inc(); } num(t.1.b.0); let q = &mut t; q.1.inc(); num(t.1.g()); }; f(); f(); num(t.1.g()); }
fn t7() { let mut v = Opt::Some(mk(10)); let mut s = S { n: 3, p: mk(20), z: C(30, 0), k: Opt::Some(mk(40)) }; let mut t = (1, mk(50), C(60, 1)); let mut f = move || { if let Opt::Some(r) = &mut s.k { r.inc(); let q = &mut r.b; q.inc(); } if let Opt::Some(P { b, .. }) = &s.k { num(b.0); } match &s { S { k: Opt::Some(p), n, .. } => { num(p.g()); num(*n); } _ => {} } }; f(); f(); }
fn main() {
    t0(); w(b'\n');
    t1(); w(b'\n');
    t2(); w(b'\n');
    t3(); w(b'\n');
    t4(); w(b'\n');
    t5(); w(b'\n');
    t6(); w(b'\n');
    t7(); w(b'\n');
}
