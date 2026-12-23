// `Self: Sized` says that the last field has a size too.
trait K { type M: ?Sized + K; const N: u8; } impl K for u8 { type M = [u8; 1]; const N: u8 = 1; } impl K for [u8; 1] { type M = [u8; 1]; const N: u8 = 2; } impl K for str { type M = [u8]; const N: u8 = 3; } impl K for [u8] { type M = [u8]; const N: u8 = 4; }
#[repr(transparent)] struct Un<T: ?Sized + K>(T::M);
impl<T: ?Sized + K> Un<T> {
    fn new(x: T::M) -> Self where T: Sized, Self: Sized, T::M: Sized { Un(x) }
    fn copy(x: &Self) -> Self where Self: Sized { unsafe { std::ptr::read(x) } }
    fn size(&self) -> usize { std::mem::size_of_val(self) }
    fn own() -> usize where Self: Sized { std::mem::size_of::<Self>() }
}
fn main() { let a = Un::<u8>::new([7]); let b = Un::copy(&a); println!("{} {} {} {}", a.size(), b.0[0], Un::<u8>::own(), <<str as K>::M as K>::N); }
