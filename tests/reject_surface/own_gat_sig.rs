// E0277: V is not Copy
trait T { type A<U: Copy>; }
fn f<X: T, V>(x: &X, a: X::A<V>) { }
fn main() { }
