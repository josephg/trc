// E0034
fn num(n: usize) { let _ = n; }
trait A { fn a(&self) -> usize { 1 } } trait B { fn a(&self) -> usize { 2 } } trait C: A + B {} impl A for u8 {} impl B for u8 {} impl C for u8 {} fn main() { let x: &dyn C = &1u8; num(x.a()); }
