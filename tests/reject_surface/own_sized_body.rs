// E0277: X may have no size
trait T { type A where Self: Sized; }
fn f<X: T + ?Sized>(x: &X) { let _a: Option<X::A> = None; }
fn main() { }
