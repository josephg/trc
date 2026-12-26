// E0521

 pub struct S { f: Box<dyn FnMut(&u8) -> &u8> } struct B<'a, 'b: 'static>(&'a u8, [&'b (); 0]); trait Hm: FnMut(&u8) -> &u8 {}
fn f<'a>(i: &'a u8, mut n: Box<dyn FnMut(&u8) -> B<'static, '_>>) -> &'static u8 { n(i).0 } //~ ERROR
fn main() {}
