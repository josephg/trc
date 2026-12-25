// E0310
#![allow(warnings)]
fn f<T: Clone + Send + Sync>(v: T) -> Box<dyn Fn() -> T> { Box::new(move || v.clone()) } //~ ERROR
fn main() {}
