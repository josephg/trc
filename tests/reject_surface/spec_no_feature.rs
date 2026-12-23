trait T { fn f(&self); }
impl<X> T for X { default fn f(&self) {} }
fn main() {}
