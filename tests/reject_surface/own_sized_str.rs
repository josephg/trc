// E0277: str has no size
trait T { type A where Self: Sized; }
impl T for str { type A = i32; }
fn main() { }
