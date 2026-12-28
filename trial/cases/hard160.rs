use lab::*; trait T { fn f(self) -> u8; }
struct S; impl S { fn f(&self) -> u8 { 1 } } impl T for S { fn f(self) -> u8 { 2 } }
fn main() { let s = S; show!(s.f()); }
