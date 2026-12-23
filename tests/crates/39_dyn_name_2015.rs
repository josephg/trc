// In 2015 `dyn` is a name, except before a bound.
//@ a.rs: ; --edition 2015
pub mod dyn { pub struct dyn; pub fn x() -> i64 { 3 } } use dyn::dyn as D; pub trait A { fn b(&self) -> i64 { 4 } } impl A for D {}
macro_rules! dyn { () => { ::dyn::dyn } }
pub fn f(x: &dyn A, y: &'static dyn (A), z: &mut (dyn A + Send), w: &dyn (::A), v: &dyn for<'a> Fn(&'a i64) -> i64) -> i64 { let dyn = x.b() + y.b() * 10 + z.b() * 100 + w.b() * 1000 + v(&5) * 10000; match dyn { 1 => 0, dyn => dyn + ::dyn::x() } }
pub fn g() -> i64 { static S: D = dyn::dyn; let d: ::dyn::dyn = dyn!(); f(&d, &S, &mut dyn!(), &d, &|x| *x + 1) }
//@ main.rs: a io
fn main() { io::n(a::g()); }
//@ expected
64447
