//! `Zeroed`: what may lie in a table before anybody has written it.
//!
//! The memory of a table comes from the system and is all 0. A wrong number that is behind the last row but within the
//! room of the table gives such a row: a wrong answer perhaps, but a value of its type and no memory of somebody else.
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicU8, AtomicUsize};

/// # Safety
/// All bytes 0 must be a value of the type. For a struct use `zeroed!`, which has this proved field by field.
pub unsafe trait Zeroed {}
macro_rules! numbers { ($($t:ty)*) => { $(unsafe impl Zeroed for $t {})* } }
numbers! { u8 u16 u32 u64 usize i32 i64 AtomicU8 AtomicU32 AtomicU64 AtomicUsize }
// SAFETY: `false`.
unsafe impl Zeroed for bool {}
// SAFETY: null, and whoever reads one asks.
unsafe impl<T> Zeroed for *const T {}
// SAFETY: it has no bytes.
unsafe impl<T: ?Sized> Zeroed for std::marker::PhantomData<T> {}
// SAFETY: Rust promises that `None` of a reference is null.
unsafe impl<T> Zeroed for Option<&'static T> {}
unsafe impl<T: Zeroed, const N: usize> Zeroed for [T; N] {}
unsafe impl<A: Zeroed, B: Zeroed> Zeroed for (A, B) {}
unsafe impl<A: Zeroed, B: Zeroed, C: Zeroed> Zeroed for (A, B, C) {}

/// Enums, and numbers with a type of their own, that are `Zeroed` because of the value named here: its bytes are looked
/// at while this compiles, and all have to be 0. A type with bytes that have no value is refused, too. `T: u32 = VALUE`
/// is for an enum with fields, where only the number of the variant is looked at: `VALUE` is a variant without any.
#[macro_export]
macro_rules! zeroed_by {
    ($($t:ty = $value:expr;)*) => {
        $( $crate::zeroed_by!(@ $t, [u8; std::mem::size_of::<$t>()], $value); )*
    };
    ($t:ty: $tag:ty = $value:path) => { $crate::zeroed_by!(@ $t, [u8; std::mem::size_of::<$tag>()], $value); };
    (@ $t:ty, $bytes:ty, $value:expr) => {
        const _: () = {
            const VALUE: $t = $value;
            // SAFETY: as many bytes as it has, or fewer. The compiler reports it if one of them has no value.
            #[allow(unsafe_code)]
            const BYTES: $bytes = unsafe { *std::ptr::from_ref(&VALUE).cast() };
            let mut i = 0;
            while i < BYTES.len() {
                assert!(BYTES[i] == 0, "the value named here is not all 0");
                i += 1;
            }
            // SAFETY: so a row of zeros is that value.
            #[allow(unsafe_code)]
            unsafe impl $crate::zeroed::Zeroed for $t {}
        };
    };
}

/// Structs that are `Zeroed` because each of their fields is. One that is not, or is not listed, does not compile.
#[macro_export]
macro_rules! zeroed { ($($t:ident $(<$($of:ident),*>)? { $($field:ident)* })*) => { $(
    // SAFETY: the fn above it only compiles if it holds for each field, and what is between them has no value.
    const _: () = {
        #[allow(dead_code)]
        fn each $(<$($of),*>)? (row: $t $(<$($of),*>)?) {
            fn is<T: $crate::zeroed::Zeroed>(_: T) {}
            let $t { $($field),* } = row;
            $(is($field);)*
        }
        // SAFETY: as said above.
        #[allow(unsafe_code)]
        unsafe impl $(<$($of),*>)? $crate::zeroed::Zeroed for $t $(<$($of),*>)? {}
    };
)* } }

zeroed_by! { derust_holding::Generation = derust_holding::Generation::FIRST; }
