// `(m!())` is no tuple, so what the macro makes is `..` alone.
macro_rules! rest { () => { .. } }
fn main() { let (rest!()) = (1, 2); }
