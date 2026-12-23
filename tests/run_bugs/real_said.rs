// two impls with one method that differ in an argument of the trait: what an associated type is tells which
trait Sp<T, I> { fn sp(&mut self, i: I) -> usize; }
struct V<T>(Vec<T>);
impl<T, I: Iterator<Item = T>> Sp<T, I> for V<T> { fn sp(&mut self, i: I) -> usize { let n = self.0.len(); self.0.extend(i); self.0.len() - n } }
impl<'a, T: 'a + Copy, I: Iterator<Item = &'a T>> Sp<&'a T, I> for V<T> { fn sp(&mut self, i: I) -> usize { self.sp(i.copied()) } }
fn main() { let mut v = V(vec![1u8]); println!("{}", v.sp([4, 5].iter())); println!("{} {:?}", v.sp([1, 2].into_iter()), v.0); }
