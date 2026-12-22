// rustc: error[E0416]: identifier `x` is bound more than once in the same pattern
struct D; impl Drop for D { fn drop(&mut self) {} } fn main() { match (D, D) { (x, x) => {} } }
