// lifetime

 pub struct S { f: Box<dyn FnMut(&u8) -> &u8> } struct B<'a, 'b: 'static>(&'a u8, [&'b (); 0]); trait Hm: FnMut(&u8) -> &u8 {}
fn i<'a>(i: &'a u8, n: &mut (dyn FnMut(&u8) -> &u8 + Send)) -> &'static u8 { n(i) } //~ ERROR
fn main() {}
