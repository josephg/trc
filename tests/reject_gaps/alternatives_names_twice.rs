// rustc: error[E0416]: identifier `x` is bound more than once in the same pattern
fn main() { match ((1i64, 2i64), 3i64) { ((x, _) | (_, x), x) if true => {} _ => {} } }
