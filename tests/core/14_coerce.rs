use std::ops::{Deref, DerefMut};
extern "C" { fn putchar(c: i32) -> i32; }
fn p(c: u8) { unsafe { putchar(c as i32); } }
fn n() { p(10); }
struct Str(&'static str);
impl Deref for Str { type Target = str; fn deref(&self) -> &str { p(b'd'); self.0 } }
struct V { a: [u8; 3], n: usize }
impl Deref for V { type Target = [u8]; fn deref(&self) -> &[u8] { p(b's'); &self.a[..self.n] } }
impl DerefMut for V { fn deref_mut(&mut self) -> &mut [u8] { p(b'S'); &mut self.a[..self.n] } }
struct B<T>(T);
impl<T> Deref for B<T> { type Target = T; fn deref(&self) -> &T { p(b'b'); &self.0 } }
impl<T> DerefMut for B<T> { fn deref_mut(&mut self) -> &mut T { p(b'B'); &mut self.0 } }
struct W { x: u8 }
fn s(x: &str) { for c in x.as_bytes().iter() { p(*c); } n(); }
fn sl(x: &[u8]) { for c in x { p(*c); } n(); }
fn slm(x: &mut [u8]) { x[0] += 1; p(x[0]); n(); }
fn w(x: &W) { p(x.x); n(); }
fn wm(x: &mut W) { x.x += 1; p(x.x); n(); }
fn i(x: &u8) { p(*x); n(); }
fn gen<T>(x: &T) -> &T { x }
fn ret<'a>(x: &'a &'a B<W>) -> &'a W { x }
fn ret2<'a>(x: &'a B<Str>) -> &'a str { if x.0.0.len() > 3 { return x; } x }
fn ret3<'a>(x: &'a mut B<V>) -> &'a mut [u8] { x }
struct F<'a> { s: &'a str, w: &'a W } struct T3<'a>(&'a str, &'a mut W); enum E<'a> { A(&'a [u8]), B { w: &'a W } }
const C: &str = &&"const";
static ST: F<'static> = F { s: &&"stat", w: &&W { x: b'w' } };
fn main() {
    let a = "one"; s(&a); s(&&a); s(&&&&a);
    let b = Str("two"); s(&b); s(&&b); let bb = B(Str("three")); s(&bb); s(&&&bb);
    let mut v = V { a: [b'x', b'y', b'z'], n: 2 }; sl(&v); sl(&&v); slm(&mut v); slm(&mut &mut v); sl(&mut v);
    let mut bv = B(B(v)); slm(&mut bv); sl(&bv); { let r = &mut bv; slm(r); slm(r); sl(r); let rr = &r; sl(rr); }
    let mut x = W { x: b'a' }; w(&x); w(&&x); w(&mut x); w(&&mut x); w(&&&mut &x); wm(&mut x); wm(&mut &mut &mut x); { let r = &mut x; wm(r); wm(r); w(r); w(&r); }
    let mut bx = B(W { x: b'k' }); w(&bx); wm(&mut bx); w(&mut bx); let c = |q: &mut B<W>| { wm(q); w(q); wm(q); }; c(&mut bx);
    let q: &W = &bx; w(q); let q: &str = &&&bb; s(q); let q: &str = { p(b'{'); &bb }; s(q); let q: &str = if q.len() == 5 { &bb } else { &b }; s(q); let q: &str = match q.len() { 5 => &b, 3 => &&"no", _ => "no" }; s(q);
    let q: &str = loop { break &bb; }; s(q); let q: &str = unsafe { &bb }; s(q);
    i(&&b'i'); i(&B(b'j')); w(ret(&&bx)); s(ret2(&bb)); ret3(&mut B(V { a: [1, 2, 3], n: 3 }))[1] = 5;
    let f = F { s: &bb, w: &&bx }; s(f.s); w(f.w); let f = F { s: &b, ..f }; s(f.s); w(f.w);
    let f = T3(&&b, &mut bx); s(f.0); wm(f.1);
    match E::A(&&V { a: [b'e'; 3], n: 3 }) { E::A(x) => sl(x), E::B { w: k } => w(k) } match (E::B { w: &B(W { x: b'W' }) }) { E::B { w: k } => w(k), _ => {} }
    let ar: [&str; 3] = [&b, "lit", &&bb]; for x in &ar { s(x); s(&x); }
    let t: (&str, &W) = (&bb, &bx); s(t.0); w(t.1);
    let g: &W = gen(&bx); w(g); w(gen(&&bx)); let mut q = "z"; q = &bb; s(q); q = &&"asgn"; s(q);
    let c = |x: &str| s(x); c(&bb); c(&&"c"); let fp: fn(&str) = s; fp(&b); s(C); s(ST.s); w(ST.w);
    let f = || -> &'static str { &&"clo" }; s(f()); let o: Option<&str> = Some(&bb); if let Some(x) = o { s(x); }
    let cp: *const W = &x; unsafe { w(&*cp); }
}
