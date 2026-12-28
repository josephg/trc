use lab::*; trait T { fn n(&self) -> u8 { 1 } fn name(&self) -> String; }
struct A; struct B(u8);
impl T for A { fn name(&self) -> String { String::from("A") } }
impl T for B { fn n(&self) -> u8 { self.0 } fn name(&self) -> String { String::from("B") } }
fn mk(b: bool) -> Box<dyn T> { if b { Box::new(A) } else { Box::new(B(7)) } }
fn use_it(t: &dyn T) -> u8 { t.n() }
fn main() { let a = mk(true); let b = mk(false); show!(a.n(), a.name(), b.n(), b.name(), use_it(&A), use_it(&*b)); }
