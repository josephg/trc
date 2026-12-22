// rustc: error[E0599]: no method named `clone` found for struct `D` in the current scope
struct D; fn main() { let a = D.clone(); }
