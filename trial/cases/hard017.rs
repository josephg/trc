use lab::*; trait Shape { type Unit; fn unit(&self) -> Self::Unit; }
struct A; struct B;
impl Shape for A { type Unit = u8; fn unit(&self) -> u8 { 3 } }
impl Shape for B { type Unit = String; fn unit(&self) -> String { String::from("b") } }
fn get<S: Shape>(s: &S) -> S::Unit { s.unit() }
fn main() { show!(get(&A) + 1, get(&B).len()); }
