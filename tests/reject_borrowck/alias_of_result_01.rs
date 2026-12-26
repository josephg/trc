// E0515
pub struct Er; pub type Res<T> = core::result::Result<T, Er>; pub struct B<'a>(&'a [u8]);
impl<'a> B<'a> { pub fn new(s: &'a [u8]) -> Res<Self> { Ok(B(s)) } pub fn n2(s: &'a [u8]) -> Result<Self, Er> { Ok(B(s)) } pub fn n3(s: &'a [u8]) -> Res<B<'a>> { Ok(B(s)) } }
mod m { pub use super::{Er, Res as Result}; pub fn f(x: &str) -> Result<&str> { Ok(x) } }
fn a() -> Res<B<'static>> { let v = vec![1]; B::new(&v) } //~ E0515
fn main() {}
