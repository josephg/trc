struct M<T>(Vec<T>);
impl<T> Extend<T> for M<T> { fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) { for x in iter { self.0.push(x); } } }
impl<'a, T: Copy + 'a> Extend<&'a T> for M<T> { fn extend<I: IntoIterator<Item = &'a T>>(&mut self, iter: I) { self.extend(iter.into_iter().cloned()); } }
struct N<T>(Vec<T>); impl<T> Extend<T> for N<T> { fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) { for x in iter { self.0.push(x); } } }
impl<'a, T: Copy + 'a> Extend<&'a T> for N<T> { fn extend<I: IntoIterator<Item = &'a T>>(&mut self, iter: I) { self.extend(iter.into_iter().copied()); } }
fn main() { let mut m = M(vec![1]); m.extend(&[3, 4]); m.extend([5]); let mut n = N(vec![1u8]); n.extend(&vec![2, 3]); println!("{:?} {:?}", m.0, n.0); }
