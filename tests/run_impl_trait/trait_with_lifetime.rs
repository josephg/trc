// The result of a fn of a trait with a lifetime has a size, too: `impl Trait` there names the lifetime.
use std::marker::PhantomData;
#[derive(Clone, Copy)] struct Any<'a, 'py>(&'a u8, PhantomData<&'py ()>);
trait Seq { type Target; fn to_array<const N: usize>(&self) -> Option<[Self::Target; N]>; }
struct No<T>(PhantomData<T>); impl<T> Seq for No<T> { type Target = T; fn to_array<const N: usize>(&self) -> Option<[T; N]> { None } }
trait From1<'a, 'py>: Sized {
    fn extract(obj: Any<'a, 'py>) -> Option<Self>;
    fn sequence(_obj: Any<'_, 'py>) -> Option<impl Seq<Target = Self>> { None::<No<Self>> }
}
trait Owned<'py>: for<'a> From1<'a, 'py> {} impl<'py, T> Owned<'py> for T where T: for<'a> From1<'a, 'py> {}
struct Bytes; impl Seq for Bytes { type Target = u8; fn to_array<const N: usize>(&self) -> Option<[u8; N]> { Some([7; N]) } }
impl<'a, 'py> From1<'a, 'py> for u8 { fn extract(o: Any<'a, 'py>) -> Option<u8> { Some(*o.0) } fn sequence(_: Any<'_, 'py>) -> Option<impl Seq<Target = u8>> { Some(Bytes) } }
impl<'a, 'py> From1<'a, 'py> for u16 { fn extract(o: Any<'a, 'py>) -> Option<u16> { Some(*o.0 as u16) } }
impl<'py, T, const N: usize> From1<'_, 'py> for [T; N] where T: Owned<'py> {
    fn extract(obj: Any<'_, 'py>) -> Option<Self> {
        if let Some(extractor) = T::sequence(obj) { return extractor.to_array(); }
        let mut n = 0; Some([(); N].map(|_| { n += 1; T::extract(obj).unwrap() }))
    }
}
fn main() { let x = 3; let a = Any(&x, PhantomData); println!("{:?} {:?}", <[u8; 2]>::extract(a), <[u16; 3]>::extract(a)); }
