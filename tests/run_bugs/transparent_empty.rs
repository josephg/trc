// Fields of `transparent` types that count for nothing, also with parameters.
mod t0 { enum V { A((), [u8; 0]) } #[repr(transparent)] struct A(u8, V); struct W<T>(T); #[repr(transparent)] struct B(W<()>, u8); }
mod t8 { use std::marker::PhantomData; #[repr(transparent)] struct A<T>(u8, PhantomData<T>, [PhantomData<T>; 3], [u8;0], (), std::marker::PhantomPinned); #[repr(transparent)] struct E([u8; 0]); struct Z; struct Y { a: Z, b: () } #[repr(transparent)] struct G(i32, Y, [Y; 2]); }
mod t9 { enum V {} #[repr(transparent)] struct A(u8, [V; 0]); }
mod ta { #[repr(align(1))] struct A1; #[repr(transparent)] struct A(u8, A1); }
fn main() {}
