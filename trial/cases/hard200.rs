use lab::*; macro_rules! count { () => { 0 }; ($h:tt $($t:tt)*) => { 1 + count!($($t)*) }; }
fn main() { show!(count!(a (b c) [d] +)); }
