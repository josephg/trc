trait T { fn f(self) -> Self; }
impl T for str { fn f(self) -> Self { self } }
fn main() {}
