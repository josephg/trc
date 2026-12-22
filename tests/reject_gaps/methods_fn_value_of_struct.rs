// rustc: error[E0599]: no associated function or constant named `wrapping_add` found for struct `S` in the current scope
struct S; fn main() { let f = S::wrapping_add; }
