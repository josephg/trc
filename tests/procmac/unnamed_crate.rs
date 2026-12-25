//@ p.rs
pub struct P(pub u8);
impl PartialEq<P> for u8 { fn eq(&self, o: &P) -> bool { *self == o.0 } }
//@ test
//@ main.rs: p
// As tests/crates/unnamed_crate.rs, with the crate `test`, which nobody names either.
#[test] fn one() { let r: &[u8] = &[]; assert_eq!(r, &[]); }
