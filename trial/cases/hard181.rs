use lab::*; trait A { fn a(&self) -> u8; } trait B: A { fn b(&self) -> u8 { self.a() + 1 } }
struct S; impl A for S { fn a(&self) -> u8 { 4 } } impl B for S {}
fn f<T: B>(t: T) -> u8 { t.a() + t.b() }
fn main() { show!(f(S)); }
