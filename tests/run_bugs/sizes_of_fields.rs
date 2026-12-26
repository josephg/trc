// zerocopy: a type for each field, named by a trait, in a struct whose last field has no size. The other fields need one.
use std::mem::{ManuallyDrop, MaybeUninit, size_of_val};
trait Field<Index> {
    type Type: ?Sized;
}
trait Layout {
    type Raw: ?Sized + Layout;
    const N: usize;
}
impl Layout for u8 {
    type Raw = MaybeUninit<u8>;
    const N: usize = 1;
}
impl<T: Layout> Layout for MaybeUninit<T> {
    type Raw = Self;
    const N: usize = 1;
}
impl<T: Layout> Layout for [T] {
    type Raw = [MaybeUninit<T>];
    const N: usize = 2;
}
#[repr(C)]
struct Slice<T, U> {
    first: T,
    last: [U],
}
struct First;
struct Last;
impl<T, U> Field<First> for Slice<T, U> {
    type Type = T;
}
impl<T, U> Field<Last> for Slice<T, U> {
    type Type = [U];
}
#[repr(C)]
struct Raw<T, U>(MaybeUninit<<Slice<T, U> as Field<First>>::Type>, ManuallyDrop<<<Slice<T, U> as Field<Last>>::Type as Layout>::Raw>)
where
    <Slice<T, U> as Field<Last>>::Type: Layout;
impl<T, U: Layout> Layout for Slice<T, U>
where
    [U]: Layout,
{
    type Raw = Raw<T, U>;
    const N: usize = <[U] as Layout>::N;
}
impl<T, U> Layout for Raw<T, U>
where
    <Slice<T, U> as Field<Last>>::Type: Layout,
{
    type Raw = Self;
    const N: usize = <<Slice<T, U> as Field<Last>>::Type as Layout>::N;
}
fn main() {
    let x: &<Slice<u8, u8> as Field<Last>>::Type = &[1, 2, 3];
    println!("{} {} {}", size_of_val(x), <Slice<u16, u8>>::N, <Raw<u16, u8> as Layout>::N);
}
