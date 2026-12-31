// `<T as Decode<'a>>::Error` where the trait itself outlives `'a`, behind another `<`.
#[derive(Debug)] pub struct DE; #[derive(Debug)] pub enum Error { A(DE) } impl From<DE> for Error { fn from(e: DE) -> Error { Error::A(e) } } impl From<core::convert::Infallible> for Error { fn from(_: core::convert::Infallible) -> Error { loop {} } }
pub trait DecodeValue<'a>: Sized { type Error: core::error::Error + From<DE> + 'static; fn v(b: &'a [u8]) -> Result<Self, Self::Error>; } impl core::fmt::Display for DE { fn fmt(&self, _: &mut core::fmt::Formatter) -> core::fmt::Result { Ok(()) } } impl core::error::Error for DE {}
pub trait FixedTag { const T: u8; } impl FixedTag for u8 { const T: u8 = 1; } impl<'a> DecodeValue<'a> for u8 { type Error = DE; fn v(b: &'a [u8]) -> Result<u8, DE> { Ok(b[0]) } }
pub trait Decode<'a>: Sized + 'a { type Error: core::error::Error + From<DE> + 'static; fn d(b: &'a [u8]) -> Result<Self, Self::Error>; }
impl<'a, T> Decode<'a> for T where T: DecodeValue<'a> + FixedTag + 'a { type Error = <T as DecodeValue<'a>>::Error; fn d(b: &'a [u8]) -> Result<Self, Self::Error> { T::v(b) } }
pub struct K<U>(pub U); impl<U> FixedTag for K<U> { const T: u8 = 2; }
impl<'a, U> DecodeValue<'a> for K<U> where U: DecodeValue<'a, Error = DE> + FixedTag + 'a { type Error = DE; fn v(b: &'a [u8]) -> Result<Self, DE> { Ok(K(U::v(b)?)) } }
impl<'a, U> TryFrom<&'a [u8]> for K<U>
where
    K<U>: Decode<'a>,
    Error: From<<K<U> as Decode<'a>>::Error>,
{
    type Error = Error;
    fn try_from(b: &'a [u8]) -> Result<Self, Error> { Ok(K::d(b)?) }
}
fn main() { let k: Result<K<u8>, Error> = K::try_from(&[7u8][..]); println!("{}", k.ok().unwrap().0); }
