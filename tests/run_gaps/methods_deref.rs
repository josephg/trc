// A method for some type arguments alone, as the crate quote has them: for others that of what the type derefs to.
use std::ops::Deref;
#[derive(Clone, Copy, Debug)] pub struct Span(u8); #[derive(Clone, Copy)] pub struct DelimSpan(u8);
pub struct GetSpan<T>(pub GetSpanInner<T>); pub struct GetSpanInner<T>(pub GetSpanBase<T>); pub struct GetSpanBase<T>(pub T);
impl GetSpan<Span> { #[inline] pub fn __into_span(self) -> Span { ((self.0).0).0 } }
impl GetSpanInner<DelimSpan> { #[inline] pub fn __into_span(&self) -> Span { Span((self.0).0.0) } }
impl<T> GetSpanBase<T> { #[allow(clippy::unused_self)] pub fn __into_span(&self) -> T { unreachable!() } }
impl<T> Deref for GetSpan<T> { type Target = GetSpanInner<T>; #[inline] fn deref(&self) -> &Self::Target { &self.0 } }
impl<T> Deref for GetSpanInner<T> { type Target = GetSpanBase<T>; #[inline] fn deref(&self) -> &Self::Target { &self.0 } }
fn main() { let d = DelimSpan(3); let g = GetSpan(GetSpanInner(GetSpanBase(d))).__into_span(); println!("{g:?}"); let g = GetSpan(GetSpanInner(GetSpanBase(Span(2)))).__into_span(); println!("{g:?}"); }
