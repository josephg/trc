// E0505
#![allow(warnings)]
use std::ops::*;
fn eat<T>(_: T) {}
#[derive(Clone, Copy)] struct N(i32);
impl AddAssign for N { fn add_assign(&mut self, o: N) { self.0 += o.0 } }
struct L<'a>(Vec<&'a str>);
impl<'a> AddAssign<&'a String> for L<'a> { fn add_assign(&mut self, o: &'a String) { self.0.push(o) } }
impl<'a> Not for &'a mut N { type Output = &'a N; fn not(self) -> &'a N { self } }
struct S(String);
impl<'a> Add<&'a str> for &'a S { type Output = &'a str; fn add(self, o: &'a str) -> &'a str { o } }
fn b() { let s = String::new(); let mut l = L(vec![]); l += &s; eat(s); eat(l); } //~ ERROR
fn main() {}
