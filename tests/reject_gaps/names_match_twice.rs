// rustc: error[E0416]: identifier `x` is bound more than once in the same pattern
fn main() { match (1, 2) { (x, x) => {} } }
