pub fn two<'a, 'b, T>(x: &'a T, y: &'b T) -> (&'a T, &'b T) where 'a: 'a, 'b: 'b { (x, y) }
pub trait Up<'a> { fn g(&self) -> &'a str; } pub trait Sub<'a>: Up<'a> {} pub fn n<'a, T: Up<'a>>(t: T) -> &'a str { t.g() }
pub trait Con<T> { fn put(&self, t: T); } pub trait All<'x, Q: 'x>: Con<(&'x Q, u8)> {} pub trait Top<'z>: Sized where Self: All<'z, &'z str> {}
pub trait Ever: Up<'static> {} fn j<T: Ever>(t: T) -> &'static str { t.g() }
fn a(x: &u8) -> &u8 { two::<'_, 'static, u8>(x, &1).0 }
fn c<'a, T: Sub<'a>>(t: T) -> &'a str { n(t) }
fn e<'a, T: Sub<'a>>(t: T) -> &'a str { t.g() }
fn h<'a, T: Top<'a>>(t: T, s: &'a &'a str) { t.put((s, 1)) }
fn main() {}
