type Any = for<'a> fn(&'a u8); type Stat = fn(&'static u8);
fn f(_: &u8) {} fn g(_: &'static u8) {}
fn main() { let (a, s): (Any, Stat) = (f, g);
 let mut v: Vec<Any> = vec![]; v.push(a); v.push(s); }
