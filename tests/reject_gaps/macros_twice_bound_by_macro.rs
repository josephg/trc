// rustc: error[E0416]: identifier `x` is bound more than once in the same pattern
macro_rules! p { ($a:ident, $b:ident) => { ($a, $b) }; } fn main() { let p!(x, x) = (1, 2); }
