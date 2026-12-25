//@ a.rs
pub struct P(pub u8);
impl PartialEq<P> for u32 { fn eq(&self, _: &P) -> bool { false } }
impl PartialEq<P> for u8 { fn eq(&self, o: &P) -> bool { *self == o.0 } }
//@ b.rs
pub fn seven() -> u8 { 7 }
//@ main.rs: a b
// Nothing here names `a`, so that rustc does not load it, and its impl does not make the type of `[]` an open question. Cargo passes all of `[dev-dependencies]`.
struct W<T>(T);
impl<A: PartialEq<B>, B> PartialEq<W<B>> for W<A> { fn eq(&self, o: &W<B>) -> bool { self.0 == o.0 } }
impl<T: std::str::FromStr> std::str::FromStr for W<T> { type Err = T::Err; fn from_str(s: &str) -> Result<Self, T::Err> { s.parse().map(W) } }
impl<T: std::fmt::Debug> std::fmt::Debug for W<T> { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { self.0.fmt(f) } }
fn main() {
    let r: &[u8] = &[];
    assert_eq!(r, &[]);
    assert_eq!(W(12u32), "12".parse().unwrap());
    println!("{}", b::seven());
}
//@ expected
7
