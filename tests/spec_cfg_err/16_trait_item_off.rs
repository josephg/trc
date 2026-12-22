// E0407: an impl defines what is off in the trait
trait T { #[cfg(off)] fn f(&self); }
impl T for i32 { fn f(&self) {} } //~
fn main() {}
