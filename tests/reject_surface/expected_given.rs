// E0308: the type argument is given, nothing is coerced to what the result should be
struct W<X>(X); trait T {} impl T for u8 {}
impl<X> W<X> { fn new(x: X) -> Self { W(x) } }
fn main() { let _c: W<&dyn T> = W::<&u8>::new(&1u8); }
