struct P<T>(T);
impl<T> P<T> { const W: ! = panic!(); } //~ ERROR E0080
fn f<T>() { let _ = P::<T>::W; }
fn main() { f::<()>(); }
