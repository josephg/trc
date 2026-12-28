use lab::*; macro_rules! twice { ($e:expr) => { { let x = 10; x + $e * 2 } } }
fn main() { let x = 1; show!(twice!(x + 1), twice!({ let x = 5; x })); }
