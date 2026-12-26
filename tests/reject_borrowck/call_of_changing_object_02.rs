// E0597

 pub struct S { f: Box<dyn FnMut(&u8) -> &u8> } struct B<'a, 'b: 'static>(&'a u8, [&'b (); 0]); trait Hm: FnMut(&u8) -> &u8 {}
fn c(n: &mut dyn FnMut(&u8) -> &u8) -> u8 { let r; { let z = 1; r = n(&z); } *r } //~ ERROR
fn main() {}
