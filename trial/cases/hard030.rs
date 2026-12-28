use lab::*; trait Name { fn name() -> &'static str; fn twice() -> usize { Self::name().len() * 2 } }
struct A; struct Bcd;
impl Name for A { fn name() -> &'static str { "a" } }
impl Name for Bcd { fn name() -> &'static str { "bcd" } fn twice() -> usize { 0 } }
fn of<T: Name>(_: &T) -> usize { T::twice() + T::name().len() }
fn main() { show!(of(&A), of(&Bcd), <A as Name>::name()); }
