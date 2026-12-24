macro_rules! first { ($e:expr) => { let ($e, _d) = (1, 2); } }
fn main() { first!(..); }
