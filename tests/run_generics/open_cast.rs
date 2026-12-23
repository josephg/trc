// `0 as _`, where only what is done with the value later tells the type.
use std::{ops::{Index, IndexMut}, slice::SliceIndex};
#[derive(Clone, Copy, Debug)] struct V<T, const N: usize>([T; N]);
trait El: Copy {} impl El for u8 {} impl El for i32 {} impl El for f64 {}
impl<T: El, const N: usize> V<T, N> { const LEN: usize = N; fn splat(x: T) -> Self { V([x; N]) } }
impl<I, T: El, const N: usize> Index<I> for V<T, N> where I: SliceIndex<[T]> { type Output = I::Output; fn index(&self, i: I) -> &I::Output { &self.0[..][i] } }
impl<I, T: El, const N: usize> IndexMut<I> for V<T, N> where I: SliceIndex<[T]> { fn index_mut(&mut self, i: I) -> &mut I::Output { &mut self.0[..][i] } }
macro_rules! div { ($($t:ty)*) => { $(impl<const N: usize> std::ops::Div for V<$t, N> { type Output = Self; fn div(self, r: Self) -> Self {
    let mut out = V::splat(0 as _);
    for i in 0..Self::LEN { out[i] = self[i] / r[i]; }
    out
} })* } }
div! { u8 i32 f64 }
fn same() -> V<u8, 4> { let v = V::splat(200 as _); v }
fn minus() -> V<i32, 2> { let v = V::splat(-3 as _); v }
fn main() {
    println!("{:?} {:?} {:?}", V([7u8, 8, 9]) / V([2, 3, 4]), V([-7, 8]) / V([2, 3]), V([1.0, 5.0]) / V([2.0, 4.0]));
    println!("{:?} {:?}", same(), minus());
    let x = 5 as _; let y: u64 = x; let z = 1 as _; let w: f32 = z; println!("{y} {w}");
    // Where `Self: El` asks for a size, as `Self: Sized` does.
    println!("{} {}", <u8 as Own>::is(V([2])), 1u8.or(3));
}
trait Own { fn is(x: V<Self, 1>) -> bool where Self: El; fn or(self, o: Self) -> Self where Self: El; }
impl Own for u8 { fn is(x: V<Self, 1>) -> bool { x.0[0] > 1 } fn or(self, o: Self) -> Self { self | o } }
