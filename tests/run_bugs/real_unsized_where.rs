use std::hash::{Hash, Hasher}; 
struct C<'a, T: ?Sized, U>(&'a T, U); trait Cap {} impl Cap for u8 {}
impl<T, U> C<'_, T, U> where T: ?Sized, U: Cap { fn borrow(&self) -> &T { self.0 } } impl<T, U> AsRef<T> for C<'_, T, U> where T: ?Sized, U: Cap { fn as_ref(&self) -> &T { self.borrow() } }
impl<T, U> Hash for C<'_, T, U> where T: Hash + ?Sized, U: Cap { fn hash<H: Hasher>(&self, state: &mut H) { self.borrow().hash(state) } }
struct H(u64); impl Hasher for H { fn finish(&self) -> u64 { self.0 } fn write(&mut self, b: &[u8]) { for x in b { self.0 = self.0 * 7 + *x as u64; } } }
fn main() { let mut h = H(0); C("ab", 1u8).hash(&mut h); println!("{}", h.finish() > 0); }
