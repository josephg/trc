// E0277: str has no such type
trait T { type A where Self: Sized; }
impl T for str {}
fn main() { let _x: Option<<str as T>::A> = None; }
