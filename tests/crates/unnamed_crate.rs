//@ a.rs
pub struct P(pub u8);
impl PartialEq<P> for u8 { fn eq(&self, o: &P) -> bool { *self == o.0 } }
//@ b.rs
pub fn seven() -> u8 { 7 }
//@ main.rs: a b
// Nothing here names `a`, so that rustc does not load it, and its impl does not make the type of `[]` an open question. Cargo passes all of `[dev-dependencies]`.
fn main() { let r: &[u8] = &[]; assert_eq!(r, &[]); println!("{}", b::seven()); }
//@ expected
7
