// error: evaluation panicked
// The same in a `const fn` that a constant calls.
struct Fail<T>(T);
impl<T> Fail<T> { const C: () = panic!(); }
const fn quiet<T>() { if false { Fail::<T>::C } }
static FOO: () = quiet::<i32>();
fn main() { FOO }
