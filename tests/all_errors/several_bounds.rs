use std::fmt::Display;
fn f<T>(x: T) -> String where T: Display + Copy { x.to_string() }
fn main() { f(vec![1]); f(String::new()); }
