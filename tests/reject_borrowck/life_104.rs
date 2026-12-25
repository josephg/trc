// E0310
#![allow(warnings)]
trait X {} trait It { type Item: X;
fn i(self) -> Self::Item; }
fn f<T: It>(v: T) -> Box<dyn X> { Box::new(v.i()) } //~ ERROR
fn main() {}
