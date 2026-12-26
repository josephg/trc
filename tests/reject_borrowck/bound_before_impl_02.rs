// lifetime

 pub trait Tr { type St; fn ch<'b>(p: &'b Self::St) -> &'b u8; } impl<S> Tr for S { type St = Self; fn ch<'b>(p: &'b Self) -> &'b u8 { let _ = p; &1 } }
 fn hi<'a>(_: &'a u8) -> impl Tr<St = ()> + use<'a> {} fn by<'b, T: Tr>(_: T, p: &'b T::St) -> &'b u8 { T::ch(p) } fn no<'b, T>(_: T, p: &'b <T as Tr>::St) -> &'b u8 { T::ch(p) }
fn h<'a, 'b, T: Tr<St = &'a u8>>(x: T, p: &'b &'a u8) -> &'a u8 { by(x, p) } //~ ERROR
fn main() {}
