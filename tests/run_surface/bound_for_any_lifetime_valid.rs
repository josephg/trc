pub fn both<T: Copy>(t: T) -> impl Fn() -> (T, T) { move || (t, t) }
pub fn deep(k: i32) -> impl Fn() -> Option<Box<dyn Fn(i32) -> i32>> { move || Some(Box::new(move |x| x + k)) }
fn a<T, U, F>(a: T, b: T, f: F) -> (U, U) where for<'a> F: Fn(&'a T) -> U { (f(&a), f(&b)) }
fn c<F>(f: F, s: &str) -> &str where for<'a> F: Fn(&'a str) -> &'a str { f(s) }
fn d() { assert!(both(3)() == (3, 3) && both("ab")().1 == "ab"); }
fn main() {}
