// error: evaluation panicked
// The same in the `drop` of what lives only in such a branch.
struct Fail<T>(T);
impl<T> Fail<T> { const C: () = panic!(); }
impl<T> Drop for Fail<T> { fn drop(&mut self) { Fail::<T>::C } }
fn called<T>(x: T) { if false { let _v = Fail(x); } }
fn main() { called(1); }
