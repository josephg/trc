trait Sp<T, I> { fn sp(&mut self, i: I) -> usize; }
struct V<T>(Vec<T>);
struct Cp<I>(I); impl<'a, T: 'a + Copy, I: Iterator<Item = &'a T>> Iterator for Cp<I> { type Item = T; fn next(&mut self) -> Option<T> { self.0.next().copied() } }
impl<T, I: Iterator<Item = T>> Sp<T, I> for V<T> { fn sp(&mut self, i: I) -> usize { let n = self.0.len(); self.0.extend(i); self.0.len() - n } }
impl<'a, T: 'a + Copy, I: Iterator<Item = &'a T>> Sp<&'a T, I> for V<T> { fn sp(&mut self, i: I) -> usize { self.sp(Cp(i)) } }
fn f<'a, I: Iterator<Item = &'a u8>>(i: I) -> usize { V(vec![1u8]).sp(Cp(i)) }
fn main() { println!("{}", f([4, 5].iter())); }
