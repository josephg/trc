// The inner object would get the address of the struct around it.
trait T {} struct W<X: ?Sized>(X);
fn f(x: *const W<dyn T>) -> *const dyn T { x as _ }
fn main() {}
