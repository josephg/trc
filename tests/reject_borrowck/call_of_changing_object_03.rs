// lifetime

 pub struct S { f: Box<dyn FnMut(&u8) -> &u8> } struct B<'a, 'b: 'static>(&'a u8, [&'b (); 0]); trait Hm: FnMut(&u8) -> &u8 {}
fn e<'a>(i: &'a u8, s: &mut S) -> &'static u8 { (s.f)(i) } //~ ERROR
fn main() {}
