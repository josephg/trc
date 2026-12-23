// A bound of the fn comes before the impls; the expected type chooses only between what is left.
trait A<X> { fn a(&self) -> X; }
impl A<u8> for u8 { fn a(&self) -> u8 { 1 } }
impl<T> A<u16> for T { fn a(&self) -> u16 { 2 } }
trait I<X> { fn i(self, x: X) -> X; }
impl<T> I<u16> for T { fn i(self, x: u16) -> u16 { x } }
impl I<u8> for u8 { fn i(self, x: u8) -> u8 { 7 } }
fn one<T: A<u8>>(t: T) -> u8 { t.a() }
fn both<T: A<u8> + A<u16>>(t: T) -> u16 { let x: u8 = t.a(); let y: u16 = t.a(); x as u16 * 10 + y }
fn named<T: A<u8>>(t: T) -> u16 { <T as A<u16>>::a(&t) }
fn g<X, T: A<X>>(t: T) -> X { t.a() }
fn through<T: A<u8> + A<u16>>(t: T) -> u16 { g(t) }
// The literal is made a `u16`, and with it the trait `I<u16>`.
fn argument<T: I<u8>>(t: T) -> u16 { I::i(t, 1) }
fn argument2<T: I<u8>>(t: T) -> u8 { let x = 1; let y = I::i(t, x); y + x }
fn into<T: Into<u8>>(t: T) -> u8 { t.into() }
fn reflexive<T: Into<u8>>(t: T) -> T { Into::<T>::into(t) }
struct W<T>(T);
impl<T> W<T> where T: A<u8> { fn g(&self) -> u8 { self.0.a() } fn h(&self) -> u16 { <T as A<u16>>::a(&self.0) } }
fn main() {
    assert!(one(1u8) == 1);
    assert!(both(1u8) == 12);
    assert!(named(1u8) == 2);
    assert!(through(1u8) == 2);
    assert!(argument(1u8) == 1);
    assert!(argument2(1u8) == 8);
    assert!(into(3u8) == 3);
    assert!(reflexive(3u8) == 3);
    assert!(W(1u8).g() == 1 && W(1u8).h() == 2);
    let x: u16 = 1u8.a();
    let y: u8 = 1u8.a();
    assert!(x == 2 && y == 1);
}
