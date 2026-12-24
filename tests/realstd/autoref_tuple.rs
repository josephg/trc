// Which impl a tuple of references takes, by value or by reference.
trait D: AsRef<str> {} impl D for str {} impl D for String {} impl<T: D + ?Sized> D for &T {}
trait C { type X; fn cc(self) -> Self::X; }
impl<'a, T, U> C for &'a (T, U) { type X = (u8, &'a T); fn cc(self) -> Self::X { (1, &self.0) } }
impl<'a, T, U> C for (&'a T, &'a U) where T: D + ?Sized, U: D + ?Sized { type X = u16; fn cc(self) -> u16 { 2 } }
fn main() {
    let mut a = vec![1u8]; let mut b = vec![2u8];
    let (l, r) = (&&mut a, &&mut b); println!("{:?}", (l, r).cc().0);
    let (l, r) = (&"a", &"b".to_string()); println!("{:?}", (l, r).cc());
    let (l, r) = (&a, &b); println!("{:?}", (l, r).cc().0);
    let (l, r) = (&&a, &&b); println!("{:?}", (l, r).cc().0);
    let (l, r) = (&1, &2); println!("{:?}", (l, r).cc().0);
}
