// E0308: what is expected of a method is not expected of its receiver
struct W<X>(X); trait T {} impl T for u8 {} impl T for u16 {}
impl<X> W<X> { fn new(x: X) -> Self { W(x) } fn or(self, _x: X) -> Self { self } }
fn main() { let _c: W<&dyn T> = W::new(&1u8).or(&2u16); }
