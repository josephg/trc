trait No { const DOES: bool = false; } impl<T: ?Sized> No for T {}
macro_rules! implements { ($ty:ty: $trait_:path) => {{ use No as _; struct Wrapper<T: ?Sized>(::std::marker::PhantomData<T>); impl<T: ?Sized + $trait_> Wrapper<T> { const DOES: bool = true; } <Wrapper<$ty>>::DOES }}; }
macro_rules! need { ($type:ty: $($trait:path),+ $(,)?) => { const _: fn() = || { fn assert_impl_all<T: ?Sized $(+ $trait)+>() {} assert_impl_all::<$type>(); }; }; }
need!(Vec<u8>: Send, Clone, std::fmt::Debug, IntoIterator<Item = u8>, From<Vec<u8>>);
fn main() { println!("{} {}", implements!(u8: Clone), implements!(str: Clone)); const X: bool = implements!(u8: Into<u16>); println!("{X}"); }
