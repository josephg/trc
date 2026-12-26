// lifetime
pub trait Up<'a> { fn g(&self) -> &'a str; } impl<T> Up<'static> for Vec<T> { fn g(&self) -> &'static str { "" } } impl<'a> Up<'a> for Option<&'a str> { fn g(&self) -> &'a str { "" } }
pub struct W<T>(T); pub trait Ky { type K; }
pub fn u<'a, T>(t: &'a Vec<T>) -> &'a str where W<T>: Up<'a> { "" }
fn e<'a, 'b, T>(x: &'a u8, t: &'b W<T>) -> W<T> where W<T>: From<&'b u8> { W::from(x) } //~ ERROR
fn main() {}
