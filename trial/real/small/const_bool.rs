struct B<T>(*const T);
struct I<T> { at: *const T, n: usize }
impl<T> I<T> { unsafe fn step<const CHECK: bool>(&mut self) -> Option<B<T>> { if CHECK && self.n == 0 { return None } self.n -= 1; let p = self.at; self.at = p.add(1); Some(B(p)) } }
impl<T> Iterator for I<T> { type Item = B<T>;
    fn next(&mut self) -> Option<B<T>> { if self.n == 0 { None } else { let nxt = unsafe { self.step::<false>() }; debug_assert!(nxt.is_some()); nxt } }
    fn fold<A, F: FnMut(A, B<T>) -> A>(self, init: A, mut f: F) -> A { let mut a = init; for b in self { a = f(a, b) } a } }
fn main() { let l = [1u16, 5, 9]; let i = I { at: l.as_ptr(), n: 3 }; let mut s = 0; for b in i { s = s * 10 + unsafe { *b.0 } } println!("{s}"); println!("{}", I { at: l.as_ptr(), n: 3 }.fold(0, |a, b| a + unsafe { *b.0 })); }
