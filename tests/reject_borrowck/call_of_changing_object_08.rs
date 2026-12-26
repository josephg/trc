// lifetime

 pub struct S { f: Box<dyn FnMut(&u8) -> &u8> } struct B<'a, 'b: 'static>(&'a u8, [&'b (); 0]); trait Hm: FnMut(&u8) -> &u8 {}
fn l<'a, T: ?Sized + FnMut(&u8) -> &u8>(i: &'a u8, n: &mut T) -> &'static u8 { n(i) } //~ ERROR
fn main() {}
