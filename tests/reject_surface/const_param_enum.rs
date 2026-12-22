enum E { A }
fn f<const X: E>() {}
fn main() { f::<{ E::A }>(); }
