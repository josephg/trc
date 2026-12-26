// E0505
#![allow(warnings)]
fn eat<T>(_: T) {}
struct L<'a>(Vec<&'a str>);
trait Put<R> { fn put(&mut self, r: R); }
impl<'a> Put<&'a String> for L<'a> { fn put(&mut self, o: &'a String) { self.0.push(o) } }
fn b() { let s = String::new(); let mut l = L(vec![]); Put::put(&mut l, &s); eat(s); eat(l); } //~ ERROR
fn c<T>(l: &mut T, s: &String) where T: for<'x> Put<&'x String> { l.put(s) }
fn main() {}
