use lab::*; trait A { fn f(self) -> u8; } impl A for u8 { fn f(self) -> u8 { 1 } } impl A for &u8 { fn f(self) -> u8 { 2 } } impl A for &mut u8 { fn f(self) -> u8 { 3 } }
fn main() { let mut x = 5u8; show!(x.f()); show!((&x).f()); show!((&mut x).f()); let r = &mut x; show!(r.f()); show!((*r).f()); let q = &&*r; show!(q.f()); }
