struct Foo<T: ?Sized>(Box<T>, T);
fn main() { let x: Foo<[u8; 1]> = Foo(Box::new([2]), [3]); let y: &Foo<[u8]> = &x; }
