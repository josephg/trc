// Closures that use captured values through references to parts of them: what each captures decides who drops what, and when.
extern "C" { fn putchar(c: i32) -> i32; }
fn w(c: u8) { unsafe { putchar(c as i32); } }
fn num(n: i32) { if n >= 10 { digits(n / 10); } w(48 + (n % 10) as u8); w(b' '); }
fn digits(n: i32) { if n >= 10 { digits(n / 10); } w(48 + (n % 10) as u8); }
fn c() -> bool { false }
struct D(i32);
impl Drop for D { fn drop(&mut self) { num(self.0); } }
struct P { a: D, b: D }
impl P { fn v(&self) -> i32 { self.b.0 } fn w(&self) { num(self.a.0); } }
impl D { fn i(&self) -> i32 { self.0 } }
struct S { x: D, p: P, z: D }
struct T { p: P, n: i32, d: D }
fn eat<X>(_x: X) {}
fn go<F: FnOnce()>(f: F) { f(); w(b'|'); }
fn t0() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { let r = &s.p; num(r.v()); }); }
fn t1() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { let r = &s.p; num(r.v()); if c() { eat(s.p); } }); }
fn t2() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { let r = &s.p; num(r.v()); }); }
fn t3() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { let r = &s.p; num(r.v()); if c() { eat(s.p); } }); }
fn t4() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { let r = &s.p.a; num(r.i()); }); }
fn t5() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { let r = &s.p.a; num(r.i()); if c() { eat(s.p); } }); }
fn t6() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { let r = &s.p.a; num(r.i()); }); }
fn t7() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { let r = &s.p.a; num(r.i()); if c() { eat(s.p); } }); }
fn t8() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { let r = &s.x; num(r.i()); }); }
fn t9() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { let r = &s.x; num(r.i()); if c() { eat(s.p); } }); }
fn t10() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { let r = &s.x; num(r.i()); }); }
fn t11() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { let r = &s.x; num(r.i()); if c() { eat(s.p); } }); }
fn t12() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { let r = &s.x; num(r.i()); let r = &s.z; num(r.i()); }); }
fn t13() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { let r = &s.x; num(r.i()); let r = &s.z; num(r.i()); if c() { eat(s.p); } }); }
fn t14() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { let r = &s.x; num(r.i()); let r = &s.z; num(r.i()); }); }
fn t15() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { let r = &s.x; num(r.i()); let r = &s.z; num(r.i()); if c() { eat(s.p); } }); }
fn t16() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { let r = &s.z; num(r.i()); let r = &s.p.a; num(r.i()); let r = &s.x; num(r.i()); }); }
fn t17() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { let r = &s.z; num(r.i()); let r = &s.p.a; num(r.i()); let r = &s.x; num(r.i()); if c() { eat(s.p); } }); }
fn t18() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { let r = &s.z; num(r.i()); let r = &s.p.a; num(r.i()); let r = &s.x; num(r.i()); }); }
fn t19() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { let r = &s.z; num(r.i()); let r = &s.p.a; num(r.i()); let r = &s.x; num(r.i()); if c() { eat(s.p); } }); }
fn t20() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { let r = &u.p; r.w(); let r = &u.p.a; num(r.i()); }); }
fn t21() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { let r = &u.p; r.w(); let r = &u.p.a; num(r.i()); if c() { eat(s.p); } }); }
fn t22() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { let r = &u.p; r.w(); let r = &u.p.a; num(r.i()); }); }
fn t23() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { let r = &u.p; r.w(); let r = &u.p.a; num(r.i()); if c() { eat(s.p); } }); }
fn t24() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { let r = &u.p.a; num(r.i()); num(u.n); }); }
fn t25() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { let r = &u.p.a; num(r.i()); num(u.n); if c() { eat(s.p); } }); }
fn t26() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { let r = &u.p.a; num(r.i()); num(u.n); }); }
fn t27() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { let r = &u.p.a; num(r.i()); num(u.n); if c() { eat(s.p); } }); }
fn t28() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { num(u.n); let r = &u.p; r.w(); let r = &u.d; num(r.i()); }); }
fn t29() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { num(u.n); let r = &u.p; r.w(); let r = &u.d; num(r.i()); if c() { eat(s.p); } }); }
fn t30() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { num(u.n); let r = &u.p; r.w(); let r = &u.d; num(r.i()); }); }
fn t31() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { num(u.n); let r = &u.p; r.w(); let r = &u.d; num(r.i()); if c() { eat(s.p); } }); }
fn t32() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { num(s.p.a.i() + s.p.b.i()); }); }
fn t33() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { num(s.p.a.i() + s.p.b.i()); if c() { eat(s.p); } }); }
fn t34() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { num(s.p.a.i() + s.p.b.i()); }); }
fn t35() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { num(s.p.a.i() + s.p.b.i()); if c() { eat(s.p); } }); }
fn t36() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { let r = &u.p.a; num(r.i()); let y = &u.d; num(y.i()); eat(u.p.b); }); }
fn t37() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { let r = &u.p.a; num(r.i()); let y = &u.d; num(y.i()); eat(u.p.b); if c() { eat(s.p); } }); }
fn t38() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { let r = &u.p.a; num(r.i()); let y = &u.d; num(y.i()); eat(u.p.b); }); }
fn t39() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { let r = &u.p.a; num(r.i()); let y = &u.d; num(y.i()); eat(u.p.b); if c() { eat(s.p); } }); }
fn t40() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { let P { a: ref k, .. } = s.p; num(k.i()); num(s.z.i()); }); }
fn t41() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { let P { a: ref k, .. } = s.p; num(k.i()); num(s.z.i()); if c() { eat(s.p); } }); }
fn t42() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { let P { a: ref k, .. } = s.p; num(k.i()); num(s.z.i()); }); }
fn t43() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { let P { a: ref k, .. } = s.p; num(k.i()); num(s.z.i()); if c() { eat(s.p); } }); }
fn t44() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { if let S { p: P { b, .. }, x, .. } = &s { num(b.i() + x.i()); } }); }
fn t45() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { if let S { p: P { b, .. }, x, .. } = &s { num(b.i() + x.i()); } if c() { eat(s.p); } }); }
fn t46() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { if let S { p: P { b, .. }, x, .. } = &s { num(b.i() + x.i()); } }); }
fn t47() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { if let S { p: P { b, .. }, x, .. } = &s { num(b.i() + x.i()); } if c() { eat(s.p); } }); }
fn t48() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { match &u { T { p, n: 23, .. } => { p.w(); } T { d, .. } => { num(d.i()); } } }); }
fn t49() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(|| { match &u { T { p, n: 23, .. } => { p.w(); } T { d, .. } => { num(d.i()); } } if c() { eat(s.p); } }); }
fn t50() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { match &u { T { p, n: 23, .. } => { p.w(); } T { d, .. } => { num(d.i()); } } }); }
fn t51() { let s = S { x: D(10), p: P { a: D(11), b: D(12) }, z: D(13) }; let u = T { p: P { a: D(21), b: D(22) }, n: 23, d: D(24) }; go(move || { match &u { T { p, n: 23, .. } => { p.w(); } T { d, .. } => { num(d.i()); } } if c() { eat(s.p); } }); }
fn main() {
    t0(); w(b'\n');
    t1(); w(b'\n');
    t2(); w(b'\n');
    t3(); w(b'\n');
    t4(); w(b'\n');
    t5(); w(b'\n');
    t6(); w(b'\n');
    t7(); w(b'\n');
    t8(); w(b'\n');
    t9(); w(b'\n');
    t10(); w(b'\n');
    t11(); w(b'\n');
    t12(); w(b'\n');
    t13(); w(b'\n');
    t14(); w(b'\n');
    t15(); w(b'\n');
    t16(); w(b'\n');
    t17(); w(b'\n');
    t18(); w(b'\n');
    t19(); w(b'\n');
    t20(); w(b'\n');
    t21(); w(b'\n');
    t22(); w(b'\n');
    t23(); w(b'\n');
    t24(); w(b'\n');
    t25(); w(b'\n');
    t26(); w(b'\n');
    t27(); w(b'\n');
    t28(); w(b'\n');
    t29(); w(b'\n');
    t30(); w(b'\n');
    t31(); w(b'\n');
    t32(); w(b'\n');
    t33(); w(b'\n');
    t34(); w(b'\n');
    t35(); w(b'\n');
    t36(); w(b'\n');
    t37(); w(b'\n');
    t38(); w(b'\n');
    t39(); w(b'\n');
    t40(); w(b'\n');
    t41(); w(b'\n');
    t42(); w(b'\n');
    t43(); w(b'\n');
    t44(); w(b'\n');
    t45(); w(b'\n');
    t46(); w(b'\n');
    t47(); w(b'\n');
    t48(); w(b'\n');
    t49(); w(b'\n');
    t50(); w(b'\n');
    t51(); w(b'\n');
}
