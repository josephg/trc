// Text of a macro is no documentation for the call of one.
macro_rules! m { () => { } }
#[doc = concat!("a", "b")]
#[allow(unused)]
m!();
fn main() {}
