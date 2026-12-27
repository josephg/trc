// Uses that are easy to overlook: rustc 1.101 finds one more, `m::n::a`.
use std::collections::HashMap;
struct A; impl A { fn new() -> A { A } fn via_value(x: u8) -> u8 { x } fn via_self(&self) { Self::inner() } fn inner() {} fn turbo<T>(&self) {} fn chained(self) -> Self { self } fn in_const() -> u8 { 1 } const fn cf() -> usize { 2 } fn in_macro(&self) -> u8 { 1 } fn in_own(&self) -> u8 { 2 } fn only_dead(&self) {} }
macro_rules! call { ($o:expr, $m:ident) => { $o.$m() } } macro_rules! path { ($p:path) => { $p(1) } } macro_rules! name { ($i:ident) => { $i } }
fn helper(x: u8) -> u8 { x } fn cb() {} fn ptr() {} fn in_arr() -> usize { 1 } const fn len() -> usize { 3 } fn p2(x: u8) -> u8 { x } fn dflt() -> u8 { 1 }
trait Shape { fn area(&self) -> u32; fn name(&self) -> String { self.dflt_helper() } fn dflt_helper(&self) -> String { String::new() } fn unused_m(&self) {} }
impl Shape for A { fn area(&self) -> u32 { hidden_helper() } } fn hidden_helper() -> u32 { 1 }
struct B; impl std::ops::Add for B { type Output = B; fn add(self, _: B) -> B { add_helper(); B } } fn add_helper() {}
impl Iterator for B { type Item = u8; fn next(&mut self) -> Option<u8> { nx() } } fn nx() -> Option<u8> { None }
trait Ext { fn ext(&self) -> usize; } impl<T> Ext for Vec<T> { fn ext(&self) -> usize { self.len() } }
trait Sup { fn sup(&self) {} } trait Sub: Sup { fn sub(&self) { self.sup() } } impl Sup for A {} impl Sub for A {}
struct Closures { f: fn() } fn gen<T: Shape>(t: &T) -> u32 { t.area() } fn asyn() {} async fn fut() { asyn() }
enum En { X, Y(u8) } impl En { fn from_u8(x: u8) -> En { if x == 0 { En::X } else { En::Y(x) } } }
mod m { pub fn a() {} pub fn b() {} pub mod n { pub fn a() {} pub fn c() {} } } use m::n::c as see;
fn dead1() { dead2(); A::new().only_dead(); } fn dead2() { dead1() }
struct G<T>(T); impl<T> G<T> { fn get(&self) -> &T { &self.0 } fn set(&mut self, t: T) { self.0 = t } } impl G<u8> { fn special(&self) {} }
pub fn main() { let a = A::new(); let v: Vec<u8> = vec![1u8].into_iter().map(A::via_value).map(helper).collect(); a.via_self(); a.turbo::<u8>(); let a = a.chained().chained(); static S: [u8; A::cf()] = [0; A::cf()]; let _ = [0u8; len()];
 println!("{} {:?} {}", a.in_macro(), v, S.len()); let _ = call!(a, in_own); let _ = path!(p2); let f = name!(cb); f(); let c = Closures { f: ptr }; (c.f)(); let _ = vec![0; in_arr()]; let d: &dyn Shape = &a; d.name(); gen(&a); let _ = B + B; for _ in B {} let _ = v.ext(); a.sub(); let _ = fut(); let _ = En::from_u8(1); m::a(); see(); let _ = HashMap::<u8, u8>::new(); let _ = G(1u8).get(); let _ = None.unwrap_or_else(dflt); }
// A parameter behind a comma is no field in a pattern.
mod told { pub struct At { msg: u8, line: u8, col: u8 } pub fn at(line: u8, col: u8, msg: u8) -> At { At { msg: msg, line: line, col: col } } } pub use told::at;
pub struct Two { a: u8, b: u8, c: u8 } pub fn two(t: Two) -> u8 { let Two { a, b: _, c } = t; a + c } pub fn make() -> Two { Two { a: 1, b: 2, c: 3 } }
