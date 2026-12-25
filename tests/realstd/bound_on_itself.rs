//! Impls whose bounds ask for the same types again, not for larger ones: that is allowed, though nobody can use them.
use std::ops::Rem;
#[allow(dead_code)]
struct My<T>(T);
impl<T, U> Rem<My<T>> for My<U> where My<U>: Rem<My<T>> {
    type Output = u8;
    fn rem(self, _: My<T>) -> Self::Output { panic!() }
}
#[allow(dead_code)]
struct Other<T>(T);
trait Tr {}
impl<T> Tr for My<T> where Other<T>: Tr {}
impl<T> Tr for Other<T> where My<T>: Tr {}
fn main() { println!("ok"); }
