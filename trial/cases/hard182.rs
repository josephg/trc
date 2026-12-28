use lab::*; trait T { fn n(&self) -> u8 { 1 } } struct S; impl T for S {}
fn tail() -> Box<dyn T> { Box::new(S) }
fn early(b: bool) -> Box<dyn T> { if b { return Box::new(S); } { Box::new(S) } }
fn main() { show!(tail().n(), early(true).n(), early(false).n()); }
