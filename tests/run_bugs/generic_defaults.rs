// Defaults may name what is before them; `>=` ends a bound and begins a default.
use std::mem::size_of;
trait Q<X> {} struct B; impl Q<u8> for B {} impl Q<Option<u8>> for B {}
struct A<T: Q<u8>= B, U = T>(T, U);
struct C<T: Q<Option<u8>>= B, const N: usize = 3, U = [T; N]>(T, U);
struct S { m: usize } struct D<const N: usize = { crate::S { m: 3 }.m }, const m: usize = N>([u8; N], [u16; m]);
mod x { #[derive(Default)] pub struct M(u32); } struct E<T = x::M, M = T>(T, M);
fn main() { let _ = S { m: 1 }.m; println!("{} {} {} {}", size_of::<A>(), size_of::<C>(), size_of::<D>(), size_of::<E>()); }
