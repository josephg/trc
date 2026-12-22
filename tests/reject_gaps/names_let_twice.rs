// rustc: error[E0416]: identifier `a` is bound more than once in the same pattern
fn main() { let (a, a) = (1, 2); }
