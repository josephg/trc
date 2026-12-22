// The type in `repr` is that of the discriminants, and says how large they are.
use std::mem::size_of;
#[repr(u8)] enum A { X = 255 } #[repr(u32)] enum B { X = u32::MAX - 1, Y } #[repr(i16)] enum C { X = -1, Y } #[repr(i64)] enum D { X } #[repr(isize)] enum E { X, Y(u8) }
enum F { X = isize::MAX - 1, Y }
const K: u16 = 700; #[repr(u16)] enum G { X = K, Y }
fn main() {
    if size_of::<A>() != 1 && size_of::<A>() != 0 || size_of::<B>() != 4 || size_of::<C>() != 2 || size_of::<E>() != 2 * size_of::<usize>() { panic!(); }
    if A::X as i32 != 255 || B::Y as u32 != u32::MAX || C::X as i64 != -1 || C::Y as u8 != 0 || G::Y as u16 != 701 || F::Y as usize != usize::MAX / 2 || F::X as isize != isize::MAX - 1 || D::X as u8 != 0 { panic!(); }
    match E::Y(3) { E::Y(n) => if n != 3 { panic!(); } E::X => panic!() }
}
