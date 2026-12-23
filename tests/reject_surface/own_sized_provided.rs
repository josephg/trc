// E0277: Self may have no size
trait T { type A where Self: Sized; fn f(&self) { let _x: Option<Self::A> = None; } }
fn main() { }
