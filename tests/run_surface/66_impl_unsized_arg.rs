// `impl Trait + ?Sized` behind a reference in an argument takes types without a size.
trait Q { fn q(&self) -> u8 { 1 } }
impl Q for str { fn q(&self) -> u8 { self.len() as u8 } }
impl Q for u8 {}
impl<T> Q for [T] { fn q(&self) -> u8 { 40 + self.len() as u8 } }
fn a(x: &(impl Q + ?Sized)) -> u8 { x.q() }
fn b<T>(_: T, x: &(impl ?Sized + Q)) -> u8 { a(x) }
fn c(y: impl Q, x: &(impl Q + ?Sized), z: Box<impl Q + ?Sized>) -> u8 { y.q() + a(x) + z.q() }
fn d(l: impl Iterator<Item = impl Into<u8>>, x: &mut (impl Q + ?Sized)) -> u8 { let mut n = x.q(); for i in l { n += i.into(); } n }
struct S<T>(T);
impl<T: Q> S<T> { fn t(&self, x: &(impl Q + ?Sized)) -> u8 { self.0.q() + x.q() } }
fn main() {
    let o: &dyn Q = &7u8;
    assert!(a("abc") == 3 && a(o) == 1 && a(&[1, 2][..]) == 42 && a(&1u8) == 1);
    assert!(b(1, "ab") == 2 && b("x", o) == 1);
    assert!(c(1u8, "abcd", Box::new(2u8)) == 6);
    assert!(d([1u8, 2].into_iter(), &mut [0u16][..]) == 44);
    assert!(S(1u8).t("abc") == 4);
}
