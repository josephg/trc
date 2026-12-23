// E0277: X is not Copy
trait T { type A where Self: Copy; }
fn f<X: T>(x: &X, a: X::A) { }
fn main() { }
