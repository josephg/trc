// What a `macro` writes sees the traits of its module.
#![feature(decl_macro)]
mod m { pub trait T { fn f(&self) -> u8 { 7 } fn new() -> u8 { 5 } } impl T for u8 {} impl T for &str {}
  pub macro call($x:expr) { ($x.f(), <u8>::new(), { let y = $x; y.f() }) } }
fn main() { println!("{:?} {:?}", m::call!("a"), m::call!(3u8)); }
