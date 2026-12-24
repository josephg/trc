// error: evaluation panicked
// A constant without a value, in a fn that only a branch names which is never taken.
struct Fail<T>(T);
impl<T> Fail<T> { const C: () = panic!(); }
fn never<T>() { if false { Fail::<T>::C } }
fn called<T>() { if false { never::<T>() } }
fn main() { called::<i32>(); }
