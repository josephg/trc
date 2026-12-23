// E0046: Q has a size
trait T { fn g() -> Self where Self: Sized; }
struct Q { a: u8, b: u8 }
impl T for Q {}
fn main() { }
