// A plain `self` whose type is a reference, by the header of the impl, lends nothing to the result.
pub struct N(u8);
pub enum E<'a, T: 'a> { A(&'a mut T) }
trait S {
    fn e<T>(self, m: &mut Vec<T>) -> Option<E<'_, T>>;
    fn f(self, m: &mut u8) -> Option<&'_ u8>;
}
impl S for N {
    fn e<T>(self, m: &mut Vec<T>) -> Option<E<'_, T>> { m.first_mut().map(E::A) }
    fn f(self, m: &mut u8) -> Option<&'_ u8> { *m += self.0; Some(m) }
}
impl S for &N {
    fn e<T>(self, m: &mut Vec<T>) -> Option<E<'_, T>> { m.last_mut().map(E::A) }
    fn f(self, m: &mut u8) -> Option<&'_ u8> { *m += 2 * self.0; Some(m) }
}
impl<'x> S for &'x str {
    fn e<T>(self: Self, m: &mut Vec<T>) -> Option<E<'_, T>> { m.get_mut(self.len()).map(E::A) }
    fn f(self, m: &mut u8) -> Option<&'_ u8> { *m += self.len() as u8; Some(m) }
}
fn main() {
    let (mut v, mut n) = (vec![3, 4, 5], 1);
    if let Some(E::A(x)) = N(1).e(&mut v) { *x += 1 }
    if let Some(E::A(x)) = (&N(1)).e(&mut v) { *x += 1 }
    if let Some(E::A(x)) = "a".e(&mut v) { *x += 1 }
    println!("{v:?} {:?}", N(1).f(&mut n));
    println!("{:?}", (&N(3)).f(&mut n));
    println!("{:?}", "abc".f(&mut n));
}
