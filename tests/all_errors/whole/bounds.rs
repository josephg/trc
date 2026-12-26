// Which bound asks for a trait, and which types implement that instead.
trait Tr<T = u8> {}
trait Sub: Tr {}
trait Other {
    type Ty: Tr;
}
trait Nobody {}
trait Several {}
struct NotTr;
struct Holder<T: Tr>(T);
mod inner {
    pub fn far<T>(_: u8, _: T)
    where
        T: super::Tr,
    {
    }
    pub struct In<T, U>(pub T, pub U);
    impl<T: super::Tr, U> In<T, U> {
        pub fn new(_t: T, _u: U) {}
    }
}
fn holder(_: Holder<NotTr>) {}
fn anon(_: impl Tr) {}
fn called<F: Fn(u8) -> u8 + Several>(_: F) {}
fn nobody<T: Nobody>() {}
impl Sub for NotTr {}
impl Other for u8 {
    type Ty = NotTr;
}
impl Tr for u8 {}
impl Several for u8 {}
impl<'a, T> Several for &'a [T] {}
impl Several for Holder<u8> {}
impl Several for (u8, u8) {}
impl Several for [u8; 2] {}
fn several(_: impl Several) {}
fn main() {
    inner::far(1, NotTr);
    anon(NotTr);
    let _ = inner::In::new(NotTr, 1);
    nobody::<u8>();
    several('c');
    several(1u16);
}
