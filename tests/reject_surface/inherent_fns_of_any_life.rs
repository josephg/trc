struct S<T>(T);
impl S<for<'a, 'b> fn(&'a u8, &'b u8) -> &'a u8> { fn m(&self) {} } //~ ERROR
impl S<for<'a> fn(&'a u8, &'a u8) -> &'a u8> { fn m(&self) {} }
fn main() {}
