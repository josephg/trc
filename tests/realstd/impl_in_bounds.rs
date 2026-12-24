// `impl Trait` in the bounds of a parameter is one more parameter.
use std::fmt::{Debug, Display};
fn a<I: Iterator<Item = impl AsRef<[u8]>>>(i: I) -> usize { i.map(|x| x.as_ref().len()).sum() }
trait Un<U: ?Sized> { fn un(&self) -> &U; }
impl Un<str> for u8 { fn un(&self) -> &str { ["p", "q"][*self as usize] } }
fn b<T: Un<impl Debug + ?Sized>, const N: usize>(x: impl Display, t: [T; N]) -> String { t.into_iter().map(|t| format!("{x}{:?}", t.un())).collect() }
struct S(u8);
impl S { fn m<I: IntoIterator<Item = impl Display>>(&mut self, i: I) -> Result<String, ()> { let r = i.into_iter().map(|x| x.to_string()).collect(); self.0 += 1; Ok(r) } }
trait T { fn t<X: PartialEq<impl Copy + From<u8>>>(&self, x: X) -> bool; }
impl T for S { fn t<X: PartialEq<impl Copy + From<u8>>>(&self, x: X) -> bool { x == self.0.into() } }
fn main() {
    println!("{} {}", a(["ab", "c"].iter()), a(vec![vec![1u8], vec![2, 3]].into_iter()));
    println!("{}", b::<u8, 2>('x', [0, 1]));
    let mut s = S(1); println!("{:?} {:?} {}", s.m([1.5, 2.5]), s.m(vec!["a"]), s.0);
    println!("{}", s.t::<u8>(3));
}
