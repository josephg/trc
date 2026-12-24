// `x[i]` where the bounds of the impl of `Index` do not hold: what `Deref` gives is indexed. A trait whose impl for a pair of references does not hold.
use std::{ops::{Deref, Index}, marker::PhantomData, any::Any};
trait CS: AsRef<str> {} impl CS for str {} impl CS for String {} impl<T: CS + ?Sized> CS for &T {}
trait CC { type C; fn cc(self) -> Self::C; }
impl<'a, T, U> CC for &'a (T, U) { type C = u8; fn cc(self) -> u8 { 1 } }
impl<'a, T: CS + ?Sized, U: CS + ?Sized> CC for (&'a T, &'a U) { type C = u16; fn cc(self) -> u16 { 2 } }
struct DD<T: ?Sized>(PhantomData<T>);
impl<T: ?Sized> DD<T> { const NEW: Self = DD(PhantomData); }
impl<T: ?Sized + Drop> Index<usize> for DD<T> { type Output = u8; fn index(&self, _: usize) -> &u8 { &7 } }
impl<T: ?Sized> Deref for DD<T> { type Target = [u8; 1]; fn deref(&self) -> &[u8; 1] { &[5] } }
struct No; struct Yes<T>(T); impl<T> Drop for Yes<T> { fn drop(&mut self) {} }
fn g<T: Any>() { let _x = DD::<Yes<T>>::NEW[0]; println!("{}", _x); }
fn main() {
    let (mut a, mut b) = (vec![1u8], vec![1u8]); let (a, b) = (&mut a, &mut b);
    match (&(a), &(b)) { (l, r) => println!("{}", (l, r).cc()) }
    println!("{} {}", (&"a", &String::new()).cc(), (&1, &"b").cc());
    println!("{} {}", DD::<No>::NEW[0_usize], DD::<Yes<u8>>::NEW[0]); g::<u8>();
    const { let _ = 1; };
}
