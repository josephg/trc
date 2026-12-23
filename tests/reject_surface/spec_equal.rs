trait T { fn f(&self) {} }
impl<X> T for X {}
impl T for u8 {}
fn main() {}
