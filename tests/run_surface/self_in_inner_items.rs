// `Self` constructs in an item within a fn of an impl without parameters.
struct S0(usize);
impl S0 { fn foo() -> usize { const C: S0 = Self(3); fn bar() -> S0 { Self(4) } mod m { pub fn x() {} } m::x(); C.0 + bar().0 } }
fn main() { println!("{}", S0::foo()); }
