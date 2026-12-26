
 pub trait Tr { type St; fn ch<'b>(p: &'b Self::St) -> &'b u8; } impl<S> Tr for S { type St = Self; fn ch<'b>(p: &'b Self) -> &'b u8 { let _ = p; &1 } }
 fn hi<'a>(_: &'a u8) -> impl Tr<St = ()> + use<'a> {} fn by<'b, T: Tr>(_: T, p: &'b T::St) -> &'b u8 { T::ch(p) } fn no<'b, T>(_: T, p: &'b <T as Tr>::St) -> &'b u8 { T::ch(p) }
fn a<T: Tr<St = ()>>(_: T) -> &'static u8 { T::ch(&()) }
fn b<'a>(x: &'a u8) -> &'static u8 { by(hi(x), &()) }
fn c<T: Tr>(p: &'static T::St) -> &'static u8 { T::ch(p) }
fn d<T>(p: &'static T) -> &'static u8 { T::ch(p) }
fn f<'a, 'b>(x: &'a u8, p: &'b &'a u8) -> &'b u8 { no(x, p) }
fn g<'a, 'b, T: Tr<St = &'a u8>>(x: T, p: &'b &'a u8) -> &'b u8 { by(x, p) }
fn main() {}
