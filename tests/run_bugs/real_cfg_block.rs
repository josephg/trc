struct V<T, A = u8>(Vec<T>, A);
impl<T, A: Copy> V<T, A> { fn retain<F: FnMut(&mut T) -> bool>(&mut self, mut f: F) -> usize {
  let n = self.0.len(); if n == 0 { return 0; }
  #[cfg(any())] { let x = 1; if x { return 5; } }
  #[cfg(any())] if n == 1 { return; }
  let l = [#[cfg(any())] { 1 }, #[cfg(any())] if n == 1 { 1 } else { 2 }, 3]; println!("{}", l.len());
  struct Guard<'a, T, A: Copy> { v: &'a mut V<T, A>, n: usize }
  impl<T, A: Copy> Drop for Guard<'_, T, A> { #[cold] fn drop(&mut self) { println!("drop {}", self.v.0.len() + self.n); } }
  let mut g = Guard { v: self, n }; for x in g.v.0.iter_mut() { if f(x) { g.n += 1; } } g.n } }
fn main() { println!("{}", V(vec![1, 2, 3], 1u8).retain(|x| *x > 1)); }
