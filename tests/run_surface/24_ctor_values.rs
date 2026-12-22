#![allow(unpredictable_function_pointer_comparisons, dead_code)]
extern "C" { fn putchar(c: i32) -> i32; }
fn o(x: i64) { unsafe { putchar(48 + (x / 10 % 10) as i32); putchar(48 + (x % 10) as i32); putchar(10); } }
struct D(u8); impl Drop for D { fn drop(&mut self) { o(self.0 as i64); } }
#[derive(Clone, Copy)] struct S(u8, i64);
#[derive(Clone, Copy)] enum E { A(i32), B(i32, u8), C }
enum G<T> { X(T), Y(T, u8) }
struct Z();
struct Big([u64; 4], D);
struct R<'a, T>(&'a T);
trait Tr { fn v(&self) -> i64; } impl Tr for u8 { fn v(&self) -> i64 { *self as i64 } }
struct Bd<T: Tr>(T, u8);
mod m { pub struct P(u8); pub fn mk() -> fn(u8) -> P { P } pub fn get(p: P) -> u8 { p.0 } }
const C: fn(u8, i64) -> S = S;
static T: [fn(i32) -> E; 2] = [E::A, E::A];
fn a() -> fn(u8, i64) -> S { S }
fn ga<T>() -> fn(T) -> G<T> { G::X }
fn gb<T>() -> usize { G::<T>::X as fn(T) -> G<T> as usize }
fn ap<A, B>(f: impl_::F<A, B>, a: A) -> B { f(a) }
mod impl_ { pub type F<A, B> = fn(A) -> B; }
fn call<A, B, Q: Fn(A) -> B>(f: Q, a: A) -> B { f(a) }
fn main() {
    o((a() as usize == S as fn(u8, i64) -> S as usize) as i64); o((C as usize == a() as usize) as i64);
    o((T[0] as usize == T[1] as usize) as i64); o((T[0] as usize == E::A as fn(i32) -> E as usize) as i64);
    o((ga::<u8>() as usize == gb::<u8>()) as i64); o((ga::<u8>() as usize == ga::<i64>() as usize) as i64 / 2);
    o((a() as usize == E::B as fn(i32, u8) -> E as usize) as i64);
    let s = a()(3, 4); o(s.0 as i64 + s.1);
    match T[1](7) { E::A(x) => o(x as i64), _ => {} }
    match call(|x| E::B(x, 2), 5) { E::B(x, y) => o((x + y as i32) as i64), _ => {} }
    match ga::<D>()(D(11)) { G::X(d) => o(d.0 as i64 + 1), G::Y(..) => {} }
    let b = call(|d| Big([1, 2, 3, 4], d), D(20)); o(b.0[3] as i64);
    let f: fn([u64; 4], D) -> Big = Big; drop_(f([9; 4], D(21)));
    let z: fn() -> Z = Z; let Z() = z();
    let x = 5u8; let r = R; o(*r(&x).0 as i64);
    let bd: fn(u8, u8) -> Bd<u8> = Bd::<u8>; let q = bd(8, 9); o(q.0.v() + q.1 as i64);
    o(m::get(m::mk()(6)) as i64);
    let c = if x > 3 { S } else { S }; o(c(1, 2).1);
    o(ap(G::X, 3u8).get() as i64); o(call(G::X, 4u8).get() as i64);
    o(Some(5u8).map(E8::W).map_or(0, |e| match e { E8::W(x) => x }) as i64);
    unsafe { ptr(D as fn(u8) -> D) }
}
enum E8 { W(u8) }
fn drop_(b: Big) { o(b.0[0] as i64); }
unsafe fn ptr(f: fn(u8) -> D) { let _d = f(33); o(1); }
impl G<u8> { fn get(&self) -> u8 { match self { G::X(x) | G::Y(x, _) => *x } } }
