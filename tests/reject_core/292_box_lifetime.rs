// error: `Box` takes 0 lifetime arguments but 1 were supplied
struct Foo<'a> { x: Box<'a, isize> }
fn main() {}
