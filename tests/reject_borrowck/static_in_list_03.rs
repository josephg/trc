// E0597
pub fn s1<'a: 'static>(_: &'a i32) {} pub fn s2<'a>(_: &'a i32) where 'a: 'static {} pub fn s3<T: 'static>(_: T) {} pub fn s4<'a, 'b: 'a>(_: &'a i32, _: &'b i32) {} pub fn s5(_: &'static i32) {} pub fn s6<'a>(_: &'a i32) -> i32 where &'a i32: 'static { 1 }
fn c() { let x = 0; s3(&x); } //~ ERROR
fn main() {}
