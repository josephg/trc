// reached the recursion limit: two more instances for each, so that memory ends before the depth does
fn num(n: usize) { let _ = n; }
struct A<T>(T);
struct B<T>(T);
trait G { fn g(&self, n: usize);
} impl G for () { fn g(&self, n: usize) { } } fn f<T>(t: &T, n: usize) { if n > 0 { f(&A(0u8), n - 1);
r::<A<T>>(n - 1);
r::<B<T>>(n - 1);
} } fn r<T>(n: usize) { if n > 0 { r::<A<T>>(n - 1);
r::<B<T>>(n - 1);
} } fn main() { f(&(), 3);
}
