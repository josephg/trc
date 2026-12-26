// lifetime
pub fn two<'a, 'b, T>(x: &'a T, y: &'b T) -> (&'a T, &'b T) where 'a: 'a, 'b: 'b { (x, y) }
pub trait Up<'a> { fn g(&self) -> &'a str; } pub trait Sub<'a>: Up<'a> {} pub fn n<'a, T: Up<'a>>(t: T) -> &'a str { t.g() }
pub trait Con<T> { fn put(&self, t: T); } pub trait All<'x, Q: 'x>: Con<(&'x Q, u8)> {} pub trait Top<'z>: Sized where Self: All<'z, &'z str> {}
pub trait Ever: Up<'static> {} fn j<T: Ever>(t: T) -> &'static str { t.g() }
fn f<'a, T: Sub<'a>>(t: T) -> &'static str { t.g() } //~ ERROR
fn main() {}
