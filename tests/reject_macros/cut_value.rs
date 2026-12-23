macro_rules! m { ($e:expr) => { #[cfg(any())] { $e } } }
fn main() { let _x = m!(3); } // removing an expression is not supported in this position
