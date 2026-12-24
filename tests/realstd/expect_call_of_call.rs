// What is expected of `f(g)(x)` tells the type of `x`.
type R<I, O, E = u8> = Result<(I, O), E>;
trait Sl { fn sl(&self, n: usize) -> Self; fn at(&self, n: usize) -> u8; } impl<'a> Sl for &'a [u8] { fn sl(&self, n: usize) -> Self { &self[n..] } fn at(&self, n: usize) -> u8 { self[n] } } impl<'a> Sl for &'a str { fn sl(&self, n: usize) -> Self { &self[n..] } fn at(&self, n: usize) -> u8 { self.as_bytes()[n] } }
trait Err<I> { fn mk(i: I) -> Self; } impl<I> Err<I> for (I, u8) { fn mk(i: I) -> Self { (i, 1) } } impl<I> Err<I> for () { fn mk(_: I) {} }
fn be<I: Sl, E: Err<I>>(i: I) -> R<I, u16, E> { if i.at(0) == 0 { return Err(E::mk(i)) } Ok((i.sl(2), (i.at(0) as u16) << 8 | i.at(1) as u16)) }
trait To { fn to(&self) -> usize; } impl To for u16 { fn to(&self) -> usize { *self as usize } } impl To for u8 { fn to(&self) -> usize { *self as usize } }
fn ld<I: Sl, N: To, E: Err<I>, F>(mut f: F) -> impl FnMut(I) -> R<I, I, E> where F: FnMut(I) -> R<I, N, E> { move |i: I| { let j = i.sl(0); let (r, n) = f(i)?; let _ = n.to(); Ok((r, j)) } }
fn main() {
    let r: R<&[u8], &[u8], (&[u8], u8)> = ld(be)(b"012346"); println!("{:?}", r);
    let _: R<&[u8], &[u8], (&[u8], u8)> = ld(be)(b"\0x");
}
