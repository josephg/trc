// E0046: the only definition of a required method is off
trait T { fn f(&self); }
impl T for i32 { #[cfg(off)] fn f(&self) {} } //~
fn main() {}
