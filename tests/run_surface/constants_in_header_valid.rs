const V: i128 = 1;
trait HF<C, F, const A: i128, const B: i128> { type Type: ?Sized; fn pj(s: *mut Self) -> *mut <Self as HF<C, F, { V }, { 0 }>>::Type where Self: HF<C, F, { V }, { 0 }>; }
struct Cl; struct F0; struct M<'a, T: ?Sized>(&'a T);
struct U<T>(T);
impl<T> HF<Cl, F0, { V }, { 0 }> for U<T> { type Type = T; fn pj(s: *mut Self) -> *mut <Self as HF<Cl, F0, { V }, { 0 }>>::Type { unsafe { &raw mut (*s).0 } } }
impl<'a, T: ?Sized> M<'a, T> { fn project<C, F, const A: i128, const B: i128>(self) -> Result<M<'a, T::Type>, u8> where T: HF<C, F, A, B> { loop {} } }
fn a<'a, T>(m: M<'a, U<T>>) -> &'a T { match m.project::<Cl, _, { V }, { 0 }>() { Ok(e) => e.0, Err(_) => loop {} } }
fn b<'a, T>(m: M<'a, U<T>>) -> &'a T { match m.project::<Cl, F0, { V }, { 0 }>() { Ok(e) => e.0, Err(_) => loop {} } }
fn d<'a, T>(m: *mut U<&'a T>) -> *mut &'a T { let x: *mut <U<&'a T> as HF<Cl, F0, { V }, { 0 }>>::Type = <U<&'a T> as HF<Cl, F0, { V }, { 0 }>>::pj(m); x }
fn main() {}
