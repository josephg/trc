// E0521
pub trait Up<'a> { fn g(&self) -> &'a str; } impl<T> Up<'static> for Vec<T> { fn g(&self) -> &'static str { "" } } impl<'a> Up<'a> for Option<&'a str> { fn g(&self) -> &'a str { "" } }
pub struct W<T>(T); pub trait Ky { type K; }
pub fn u<'a, T>(t: &'a Vec<T>) -> &'a str where W<T>: Up<'a> { "" }
fn c<'a, T>(t: &'a Vec<T>) -> &'a str where W<T>: Up<'static> { u(t) } //~ ERROR
fn main() {}
