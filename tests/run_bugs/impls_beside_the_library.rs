// A generic body of the library is read once more for `str`, and must not see the program's impls: with one more of `Borrow` or `AsRef` for `[u8]`
// a type in `join` stayed open.
use std::borrow::Borrow;
#[repr(transparent)] struct Q([u8]);
fn q(b: &[u8]) -> &Q { unsafe { std::mem::transmute(b) } }
impl Borrow<Q> for [u8] { fn borrow(&self) -> &Q { q(self) } }
impl AsRef<Q> for [u8] { fn as_ref(&self) -> &Q { q(self) } }
impl Borrow<Q> for String { fn borrow(&self) -> &Q { q(self.as_bytes()) } }
fn main() {
    println!("{} {:?}", vec!["a".to_string(), "b".to_string()].join("-"), [vec![1u8, 2], vec![3]].join(&[7u8, 8][..]));
    let n: &Q = [1u8, 2][..].borrow(); let m: &Q = [1u8][..].as_ref(); println!("{} {}", n.0.len(), m.0.len());
}
