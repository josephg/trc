macro_rules! m { ($e:expr) => { #[cfg(any())] { $e } } }
fn f() -> u32 { m!(3) } // mismatched types
fn main() { f(); }
