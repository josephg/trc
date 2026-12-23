// Moves out of an owned box, of all of it or a part.
#![allow(unused)] use std::pin::Pin; use std::ops::Deref; extern "C" { fn putchar(c: i32) -> i32; } fn o(x: i32) { if x > 9 { o(x / 10); } unsafe { putchar(48 + x % 10); } } fn sp() { unsafe { putchar(32); } } struct N(u8); impl N { fn s(self) { o(self.0 as i32); sp(); } } struct D(i32); impl D { fn s(self) { unsafe { putchar(61); } o(self.0); sp(); } } impl Drop for D { fn drop(&mut self) { unsafe { putchar(100); } o(self.0); sp(); } } struct Q(N, N); struct R(D, D); struct Sq(i64, D); struct S { b: Box<N>, d: Box<D>, q: Box<R> } enum E { A(N, N), B(D) } struct My(Box<N>); impl Deref for My { type Target = N; fn deref(&self) -> &N { &self.0 } } trait T { fn t(self: Box<Self>); } impl T for Sq { fn t(self: Box<Self>) { let Sq(a, _d) = *self; o(a as i32); sp(); } } impl T for Q { fn t(self: Box<Self>) { let Q(a, _d) = *self; a.s(); } }
fn t1() { let b = Box::new(Q(N(1), N(2))); let x = b.0; let y = b.1; x.s(); y.s(); }
fn t2() { let b = Box::new(R(D(1), D(2))); let x = b.0; let y = b.1; x.s(); y.s(); }
fn t3() { let b = Box::new(R(D(1), D(2))); let x = b.0; x.s(); }
fn t4() { let b = Box::new(N(1)); let x = *b; x.s(); }
fn t5() { let b = Box::new(D(1)); let x = *b; x.s(); }
fn t6() { Box::new(Sq(3, D(1))).t(); Box::new(Q(N(3), N(4))).t(); let b: Box<dyn T> = Box::new(Sq(5, D(6))); b.t(); }
fn t7() { let b = Box::new(E::A(N(1), N(2))); match *b { E::A(x, y) => { x.s(); y.s(); } E::B(d) => d.s() } }
fn t8() { let b = Box::new(E::B(D(1))); match *b { E::A(x, y) => { x.s(); y.s(); } E::B(d) => d.s() } }
fn t9() { let b = Box::new((N(1), N(2))); let (_p, q) = *b; q.s(); }
fn t10() { let b = Box::new((D(1), D(2))); let (_p, q) = *b; q.s(); }
fn t11() { let b = Box::new((D(1), D(2))); let (_, q) = *b; q.s(); }
fn t12() { let b = Box::new(Box::new(N(1))); let x = **b; x.s(); }
fn t13() { let b = Box::new(Box::new(D(1))); let x = **b; x.s(); }
fn t14() { let b = Box::new(Box::new(R(D(1), D(2)))); let x = b.1; x.s(); }
fn t15() { let s = S { b: Box::new(N(1)), d: Box::new(D(2)), q: Box::new(R(D(3), D(4))) }; let x = *s.b; x.s(); let y = *s.d; y.s(); let z = s.q.1; z.s(); }
fn t16() { let t = (Box::new(N(1)), Box::new(D(2))); let x = *t.0; let y = *t.1; x.s(); y.s(); }
fn t17() { let b = Box::new(N(1)); let f = move || *b; f().s(); }
fn t18() { let b = Box::new(D(1)); let f = move || *b; f().s(); }
fn t19() { let b = Box::new(R(D(1), D(2))); let f = move || b.1; f().s(); }
fn t20() { let b = Box::new(Q(N(1), N(2))); let f = move || { let x = b.1; x.s() }; f(); }
fn t21() { let b = Box::new(Q(N(1), N(2))); let f = || b.1; f().s(); }
fn t22() { let b = Box::new(Some(N(3))); if let Some(n) = *b { n.s(); } }
fn t23() { let b = Box::new(Some(D(3))); if let Some(n) = *b { n.s(); } }
fn t24() { let b: Box<[D; 2]> = Box::new([D(1), D(2)]); let [x, y] = *b; y.s(); x.s(); }
fn t25() { let b: Box<[N; 2]> = Box::new([N(1), N(2)]); let [x, y] = *b; y.s(); x.s(); }
fn t26() { let b = Box::new([N(1), N(2)]); for n in *b { n.s(); } }
fn t27() { let b = Box::new(R(D(1), D(2))); let c = Box::new(R { 1: D(9), ..*b }); let R(x, y) = *c; y.s(); x.s(); }
fn t28() { let b = Box::new(N(1)); let c = if b.0 > 0 { *b } else { N(4) }; c.s(); }
fn t29() { fn f(b: Box<N>) -> N { *b } f(Box::new(N(5))).s(); fn g<T>(b: Box<T>) -> T { *b } g(Box::new(N(5))).s(); g(Box::new(D(5))).s(); }
fn t30() { let x = *Box::new(N(1)); x.s(); let y = Box::new(Q(N(1), N(2))).1; y.s(); let z = Box::new(R(D(1), D(2))).1; z.s(); }
fn t31() { let b = Box::new((N(1), 5)); let mut n = 0; loop { n += 1; if n == 2 { let (x, k) = *b; x.s(); break; } } }
fn t32() { let mut b = Box::new(R(D(1), D(2))); drop(b.0); b.0 = D(7); let x = b.0; x.s(); }
fn t33() { let b = [Box::new(N(1)), Box::new(N(2))]; let [p, q] = b; let x = *q; x.s(); }
fn t34() { let b = Some(Box::new(Q(N(1), N(2)))); if let Some(b) = b { let Q(x, y) = *b; y.s(); x.s(); } }
fn main() { t1(); unsafe { putchar(10); } t2(); unsafe { putchar(10); } t3(); unsafe { putchar(10); } t4(); unsafe { putchar(10); } t5(); unsafe { putchar(10); } t6(); unsafe { putchar(10); } t7(); unsafe { putchar(10); } t8(); unsafe { putchar(10); } t9(); unsafe { putchar(10); } t10(); unsafe { putchar(10); } t11(); unsafe { putchar(10); } t12(); unsafe { putchar(10); } t13(); unsafe { putchar(10); } t14(); unsafe { putchar(10); } t15(); unsafe { putchar(10); } t16(); unsafe { putchar(10); } t17(); unsafe { putchar(10); } t18(); unsafe { putchar(10); } t19(); unsafe { putchar(10); } t20(); unsafe { putchar(10); } t21(); unsafe { putchar(10); } t22(); unsafe { putchar(10); } t23(); unsafe { putchar(10); } t24(); unsafe { putchar(10); } t25(); unsafe { putchar(10); } t26(); unsafe { putchar(10); } t27(); unsafe { putchar(10); } t28(); unsafe { putchar(10); } t29(); unsafe { putchar(10); } t30(); unsafe { putchar(10); } t31(); unsafe { putchar(10); } t32(); unsafe { putchar(10); } t33(); unsafe { putchar(10); } t34(); unsafe { putchar(10); }  }
