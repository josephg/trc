struct S;
trait T { #[derive(Clone)] fn f(); }
impl T for S { fn f() {} }
fn main() {}
