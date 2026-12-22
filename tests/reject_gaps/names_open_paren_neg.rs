// rustc: error[E0284]: type annotations needed
fn d<T: Mk>() -> T { T::mk() } trait Mk { fn mk() -> Self; } impl Mk for i8 { fn mk() -> i8 { 4 } } impl Mk for u16 { fn mk() -> u16 { 5 } } fn main() { let w = 1i8 - (d()); }
