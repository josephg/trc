//! `Zeroed`: what may lie in a table before anybody has written it.
//!
//! The memory of a table comes from the system and is all 0. A wrong number that is behind the last row but within the
//! room of the table gives such a row: a wrong answer perhaps, but a value of its type and no memory of somebody else.
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicU8};

/// # Safety
/// All bytes 0 must be a value of the type. For a struct use `zeroed!`, which has this proved field by field.
pub unsafe trait Zeroed {}
macro_rules! numbers { ($($t:ty)*) => { $(unsafe impl Zeroed for $t {})* } }
numbers! { u8 u16 u32 u64 usize i32 i64 AtomicU8 AtomicU32 AtomicU64 }
// `false`.
unsafe impl Zeroed for bool {}
// Null: whoever reads one asks.
unsafe impl<T> Zeroed for *const T {}
// SAFETY: Rust promises that `None` of a reference is null.
unsafe impl<T> Zeroed for Option<&'static T> {}
unsafe impl<T: Zeroed, const N: usize> Zeroed for [T; N] {}
unsafe impl<A: Zeroed, B: Zeroed> Zeroed for (A, B) {}
unsafe impl<A: Zeroed, B: Zeroed, C: Zeroed> Zeroed for (A, B, C) {}

/// Structs that are `Zeroed` because each of their fields is. One that is not, or is not listed, does not compile.
#[macro_export]
macro_rules! zeroed { ($($t:ident { $($field:ident)* })*) => { $(
    // SAFETY: the fn above it only compiles if it holds for each field, and what is between them has no value.
    const _: () = {
        #[allow(dead_code)]
        fn each(row: $t) {
            fn is<T: $crate::zeroed::Zeroed>(_: T) {}
            let $t { $($field),* } = row;
            $(is($field);)*
        }
        unsafe impl $crate::zeroed::Zeroed for $t {}
    };
)* } }
