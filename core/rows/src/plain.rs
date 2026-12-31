//! `Plain`: what is written into an image as it lies in memory, and read from there.
use std::sync::atomic::{AtomicU32, AtomicU64};

/// Its bytes are all of it: there is no gap between its fields, and any bytes are a value.
/// # Safety
/// Just that. For a struct use `plain!`, which has it proved field by field.
pub unsafe trait Plain: Sized {
    /// Is there really no gap? Of a pair only its size tells. `bytes` and the others ask while compiling.
    const WHOLE: bool = true;
}
macro_rules! numbers { ($($t:ty)*) => { $(unsafe impl Plain for $t {})* } }
numbers! { u8 u16 u32 u64 usize i32 i64 AtomicU32 AtomicU64 }
// SAFETY: one behind the other, as each is as long as a multiple of its alignment.
unsafe impl<T: Plain, const N: usize> Plain for [T; N] {
    const WHOLE: bool = T::WHOLE;
}
// SAFETY: a pair with a gap says so.
unsafe impl<A: Plain, B: Plain> Plain for (A, B) {
    const WHOLE: bool = A::WHOLE && B::WHOLE && size_of::<(A, B)>() == size_of::<A>() + size_of::<B>();
}
unsafe impl<A: Plain, B: Plain, C: Plain> Plain for (A, B, C) {
    const WHOLE: bool =
        A::WHOLE && B::WHOLE && C::WHOLE && size_of::<(A, B, C)>() == size_of::<A>() + size_of::<B>() + size_of::<C>();
}

/// Structs of which each field is `Plain`, and that are as long as these together. Else it does not compile.
#[macro_export]
macro_rules! plain { ($($t:ident { $($field:tt)* })*) => { $(
    const _: () = {
        // One that is not listed is a gap to the sum below.
        #[allow(dead_code)]
        fn each(row: $t) {
            fn is<T: $crate::plain::Plain>(_: T) {}
            $(is(row.$field);)*
        }
        const fn size<T, F>(_: fn(&T) -> &F) -> usize {
            size_of::<F>()
        }
        // SAFETY: each field is, and `WHOLE` is right.
        #[allow(unsafe_code)]
        unsafe impl $crate::plain::Plain for $t {
            const WHOLE: bool = 0 $(+ size(|x: &$t| &x.$field))* == size_of::<$t>();
        }
    };
)* } }
/// A number with a type of its own.
#[macro_export]
macro_rules! plain_keys { ($($t:ty: $of:ty;)*) => { $(
    const _: () = {
        assert!(size_of::<$t>() == size_of::<$of>());
        // SAFETY: it is `repr(transparent)` over a number, and what it means is not asked of the type system.
        #[allow(unsafe_code)]
        unsafe impl $crate::plain::Plain for $t {}
    };
)* } }

/// A list that is written, or lies in an image for good.
pub type Written<T> = std::borrow::Cow<'static, [T]>;
/// What lies there.
pub fn bytes<T: Plain>(l: &[T]) -> &[u8] {
    const { assert!(T::WHOLE) };
    // SAFETY: `Plain` has no gaps, whose bytes would have no value.
    unsafe { std::slice::from_raw_parts(l.as_ptr() as *const u8, std::mem::size_of_val(l)) }
}
pub fn bytes_of<T: Plain>(x: &T) -> &[u8] {
    bytes(std::slice::from_ref(x))
}
/// The rows that lie there, one behind the other.
pub fn list<T: Plain>(b: &[u8]) -> &[T] {
    const { assert!(T::WHOLE) };
    assert!(b.as_ptr().cast::<T>().is_aligned() || b.is_empty(), "a list lies at an odd place");
    if b.is_empty() {
        return &[];
    }
    // SAFETY: it is aligned, not longer than `b`, and any bytes are a value.
    unsafe { std::slice::from_raw_parts(b.as_ptr() as *const T, b.len() / size_of::<T>()) }
}
/// The one that `b` begins with, wherever that lies.
pub fn read<T: Plain>(b: &[u8]) -> T {
    const { assert!(T::WHOLE) };
    assert!(b.len() >= size_of::<T>());
    // SAFETY: so many bytes are there, and any are a value.
    unsafe { std::ptr::read_unaligned(b.as_ptr() as *const T) }
}
#[test]
fn there_and_back() {
    let l: &'static [(u32, u32)] = &[(1, 2), (3, 4)];
    assert_eq!(list::<(u32, u32)>(bytes(l)), l);
    assert_eq!(read::<(u32, u32)>(&bytes(l)[8..]), (3, 4));
    assert!(list::<u64>(&[]).is_empty());
}
