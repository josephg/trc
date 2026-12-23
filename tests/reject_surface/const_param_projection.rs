trait I { type I; } impl<T> I for T { type I = T; }
fn f<const X: <i32 as I>::I>() { assert!(X == 12); } //~ ERROR
fn main() { f::<12>(); }
