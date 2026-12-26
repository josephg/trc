
 pub struct S { f: Box<dyn FnMut(&u8) -> &u8> } struct B<'a, 'b: 'static>(&'a u8, [&'b (); 0]); trait Hm: FnMut(&u8) -> &u8 {}
fn b<'a>(i: &'a u8, n: &mut dyn FnMut(&u8) -> &u8) -> &'a u8 { n(i) }
fn d(n: &mut dyn FnMut(&u8) -> &u8) -> u8 { let z = 1; let r = n(&z); *r }
fn h<'a>(i: &'a u8, n: &mut dyn Hm) -> &'a u8 { n(i) }
fn j<'a>(i: &'a u8, n: &mut dyn FnMut(&'a u8) -> &'a u8) -> &'a u8 { n(i) }
fn main() {}
