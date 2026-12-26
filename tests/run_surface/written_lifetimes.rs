#![allow(warnings)]
use std::collections::HashMap;
fn id<T>(t: T) -> T { t }
struct St<T>(T); struct Br<T> { t: T } enum En<T> { V(T), W { t: T }, N }
struct A<'a, T = u8> { x: &'a u32, t: T } impl<'a, T> A<'a, T> { fn new(x: &'a u32, t: T) -> Self { A { x, t } } fn get<'b, U>(&'b self, u: &'b U) -> &'a u32 { self.x } }
type Al<'a> = A<'a, &'a u8>; type Two<T> = St<(T, T)>;
static S: u32 = 3;
fn f1<'a>(c: &'a u32) -> &'a u32 { let d = 1; let v = id::<&'a u32>(c); let w = id::<&u32>(&d); let x = St::<&'a u32>(c); let y = St::<&'_ u32>(&d); let z = St::<&u32>(&d); x.0 }
fn f2<'a>(c: &'a u32) -> A<'a, u8> { let d = 5; let e = A::<'_, u8>::new(&d, 1); let g = A::<&'static str>::new(&d, "a"); let h = <A<'_, u8>>::new(&d, 1); A::<'a, u8>::new(c, 1) }
fn f3<'a>(c: &'a u32) { let d = 5; let Br::<&'a u32> { t } = Br { t: c }; let St::<&u32>(u) = St(&d); let En::W::<&'a u32> { t: _ } = (En::W { t: c }) else { return }; match En::V(c) { En::<&'a u32>::V(x) => {} En::V(x) => {} _ => {} } }
fn f4<'a>(c: &'a u8, x: &'a u32) { let l = Al::<'a>::new(x, c); let m = HashMap::<&'a u32, Vec<&'a u8>>::new(); let v = Vec::<&'static str>::with_capacity(2); let n = 1u8; let mut m2 = HashMap::<&'static str, &u8>::new(); m2.insert("a", &n); let o = Option::<&'static u32>::None; let p = None::<&'a u32>; }
fn f5<'a>(a: &A<'a, u8>) -> &'a u32 { let n = 1u8; let m = 2u8; a.get::<u8>(&n); A::<'a, u8>::get::<u8>(a, &m); <A<'a, u8>>::get(a, &m) }
fn f6() { let r: Vec<&'static u32> = Vec::<&'static u32>::from([&S]); let s = "a b"; let t = s.split(' ').collect::<Vec<&str>>(); let u = String::from("x"); let w = std::iter::once(&*u).collect::<Vec<&str>>(); let q = Box::<dyn Fn(&'static str) -> u8>::from(Box::new(|s| 1u8) as Box<dyn Fn(&'static str) -> u8>); }
fn f7<'a>(c: &'a u32) -> impl Fn() -> &'a u32 { move || { let d = 4; let x = St::<&'a u32>(c); let y = St::<&u32>(&d); id::<&'a u32>(x.0) } }
impl<'a> St<&'a u32> { fn mk(x: &'a u32) -> Self { St::<&'a u32>(x) } fn two(x: &'a u32) -> &'a u32 { let k = 1; St::<&u32>::mk(&k); St::<&'a u32>::mk(x).0 } }
fn main() {}
