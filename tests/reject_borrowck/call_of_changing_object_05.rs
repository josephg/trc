// lifetime

 pub struct S { f: Box<dyn FnMut(&u8) -> &u8> } struct B<'a, 'b: 'static>(&'a u8, [&'b (); 0]); trait Hm: FnMut(&u8) -> &u8 {}
fn g<'a>(i: &'a u8, n: &mut dyn Hm) -> &'static u8 { n(i) } //~ ERROR
fn main() {}
