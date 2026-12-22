mod m { struct P { x: u32 } pub fn f() -> u32 { mk().x + W(P { x: 1 }).0.x } fn mk() -> P { P { x: 2 } } struct W<T>(T); pub struct S { p: P } impl S { pub fn new() -> S { S { p: mk() } } pub fn x(&self) -> u32 { self.p.x } fn p(&self) -> &P { &self.p } pub fn y(&self) -> u32 { self.p().x } } }
fn main() { m::f(); m::S::new().x(); m::S::new().y(); }
