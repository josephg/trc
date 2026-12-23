// `s[i]` where `S: Index<..> + ?Sized` is a parameter: the reference may be one word or two
use std::ops::{Index, IndexMut, Range, RangeFrom};
fn a<S: Index<RangeFrom<usize>, Output = S> + ?Sized>(mut s: &S) -> &S { s = &s[1..]; loop { if s as *const S as *const u8 as usize == 0 { continue; } break; } s = &s[{ let n = 1; n }..]; s }
fn b<S: Index<Range<usize>> + ?Sized>(s: &S) -> &S::Output { let r = 1..3; &s[r] }
fn c<S: Index<usize, Output = u32> + ?Sized>(s: &S, i: usize) -> u32 { s[i] + s[s[0] as usize] }
fn d<S: IndexMut<usize, Output = u32> + ?Sized>(s: &mut S, i: usize) { s[i] += 5; s[0] = s[i] * 2; }
struct Tri; impl Index<usize> for Tri { type Output = u32; fn index(&self, i: usize) -> &u32 { &[0, 1, 3, 6, 10][i] } }
struct Tail<T: ?Sized> { n: usize, t: T }
impl<T: ?Sized + Index<usize>> Index<usize> for Tail<T> { type Output = T::Output; fn index(&self, i: usize) -> &T::Output { &self.t[i + self.n] } }
fn e<T: ?Sized>(t: &Tail<T>) -> &T::Output where T: Index<usize> { &t[1] }
fn main() {
    println!("{} {:?}", a("{e9}ab"), a(&[1u8, 2, 3, 4][..]));
    println!("{} {:?}", b("abcd"), b(&[1i64, 2, 3, 4][..]));
    println!("{} {}", c(&[1u32, 2, 3][..], 2), c(&Tri, 4));
    let mut v = [1, 2, 3]; d(&mut v[..], 2); println!("{:?}", v);
    let t: &Tail<[u8]> = &Tail { n: 1, t: [7, 8, 9] }; println!("{}", e(t));
    println!("{}", e(&Tail { n: 0, t: vec!["x", "y"] }));
}
