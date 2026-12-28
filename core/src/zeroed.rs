//! `Zeroed`: what may lie in a table before anybody has written it.
//!
//! The memory of a table comes from the system and is all 0. A wrong number that is behind the last row but within the
//! room of the table gives such a row: a wrong answer perhaps, but a value of its type and no memory of somebody else.
use std::mem::offset_of;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicU8, AtomicUsize};

/// # Safety
/// All bytes 0 must be a value of the type. For a struct use `zeroed!`, which has this proved field by field.
pub unsafe trait Zeroed: Sized {
    /// Where each field begins, and how many bytes it has. What is between them has no value, but whatever was there
    /// before: a table that is written to a file has to be cleared there, see `gaps`.
    const FIELDS: &'static [(usize, usize)];
    /// Is it an enum with fields? Where these are is another place for each variant.
    const VARIES: bool = false;
    /// All of it has a value.
    const WHOLE: bool = {
        let (mut n, mut i) = (0, 0);
        while i < Self::FIELDS.len() {
            n += Self::FIELDS[i].1;
            i += 1;
        }
        n == size_of::<Self>() && !Self::VARIES
    };
}
/// `FIELDS` of a type without gaps.
pub const fn whole<T>() -> &'static [(usize, usize)] {
    const { &[(0, size_of::<T>())] }
}
/// The size of a field, which must have no gap itself.
pub const fn size<T, F: Zeroed>(_: fn(&T) -> &F) -> usize {
    assert!(F::WHOLE, "a field has a gap in it");
    size_of::<F>()
}
/// The stretches between the fields of a `T`: where each begins, and its length.
pub fn gaps<T: Zeroed>() -> Vec<(usize, usize)> {
    const { assert!(!T::VARIES, "where the gaps of an enum are depends on its variant") };
    let is_filled = |at: usize| T::FIELDS.iter().any(|f| (f.0..f.0 + f.1).contains(&at));
    let mut l: Vec<(usize, usize)> = vec![];
    for at in (0..size_of::<T>()).filter(|at| !is_filled(*at)) {
        match l.last_mut() {
            Some(gap) if gap.0 + gap.1 == at => gap.1 += 1,
            _ => l.push((at, 1)),
        }
    }
    l
}
macro_rules! numbers { ($($t:ty)*) => { $(unsafe impl Zeroed for $t {
    const FIELDS: &'static [(usize, usize)] = whole::<$t>();
})* } }
numbers! { u8 u16 u32 u64 usize i32 i64 AtomicU8 AtomicU32 AtomicU64 AtomicUsize }
// SAFETY: `false`.
unsafe impl Zeroed for bool {
    const FIELDS: &'static [(usize, usize)] = whole::<Self>();
}
// SAFETY: null, and whoever reads one asks.
unsafe impl<T> Zeroed for *const T {
    const FIELDS: &'static [(usize, usize)] = whole::<Self>();
}
// SAFETY: Rust promises that `None` of a reference is null.
unsafe impl<T> Zeroed for Option<&'static T> {
    const FIELDS: &'static [(usize, usize)] = whole::<Self>();
}
unsafe impl<T: Zeroed, const N: usize> Zeroed for [T; N] {
    const FIELDS: &'static [(usize, usize)] = {
        assert!(T::WHOLE, "a list of what has gaps");
        whole::<Self>()
    };
}
unsafe impl<A: Zeroed, B: Zeroed> Zeroed for (A, B) {
    const FIELDS: &'static [(usize, usize)] =
        &[(offset_of!(Self, 0), size(|x: &Self| &x.0)), (offset_of!(Self, 1), size(|x: &Self| &x.1))];
}
unsafe impl<A: Zeroed, B: Zeroed, C: Zeroed> Zeroed for (A, B, C) {
    const FIELDS: &'static [(usize, usize)] = &[
        (offset_of!(Self, 0), size(|x: &Self| &x.0)),
        (offset_of!(Self, 1), size(|x: &Self| &x.1)),
        (offset_of!(Self, 2), size(|x: &Self| &x.2)),
    ];
}

/// Enums, and numbers with a type of their own, that are `Zeroed` because of the value named here: its bytes are looked
/// at while this compiles, and all have to be 0. A type with bytes that have no value is refused, too. `T: u32 = VALUE`
/// is for an enum with fields, where only the number of the variant is looked at: `VALUE` is a variant without any.
#[macro_export]
macro_rules! zeroed_by {
    ($($t:ty = $value:expr;)*) => {
        $( $crate::zeroed_by!(@ $t, [u8; std::mem::size_of::<$t>()], $value, false); )*
    };
    ($t:ty: $tag:ty = $value:path) => { $crate::zeroed_by!(@ $t, [u8; std::mem::size_of::<$tag>()], $value, true); };
    (@ $t:ty, $bytes:ty, $value:expr, $varies:expr) => {
        const _: () = {
            const VALUE: $t = $value;
            // SAFETY: as many bytes as it has, or fewer. The compiler reports it if one of them has no value.
            const BYTES: $bytes = unsafe { *std::ptr::from_ref(&VALUE).cast() };
            let mut i = 0;
            while i < BYTES.len() {
                assert!(BYTES[i] == 0, "the value named here is not all 0");
                i += 1;
            }
            // SAFETY: so a row of zeros is that value.
            unsafe impl $crate::zeroed::Zeroed for $t {
                // If not, all of its bytes were looked at just now, so each has a value.
                const VARIES: bool = $varies;
                const FIELDS: &'static [(usize, usize)] = $crate::zeroed::whole::<$t>();
            }
        };
    };
}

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
        // SAFETY: as said above.
        unsafe impl $crate::zeroed::Zeroed for $t {
            const FIELDS: &'static [(usize, usize)] =
                &[$((std::mem::offset_of!($t, $field), $crate::zeroed::size(|x: &$t| &x.$field))),*];
        }
    };
)* } }

#[cfg(test)]
mod tests {
    use super::*;

    #[repr(C)]
    struct Row {
        a: u8,
        b: u32,
        c: bool,
    }
    zeroed! { Row { a b c } }

    #[test]
    fn gaps_are_what_no_field_has() {
        assert_eq!(gaps::<Row>(), [(1, 3), (9, 3)]);
        assert_eq!(gaps::<[u32; 3]>(), []);
        assert_eq!(gaps::<(u32, u8)>().iter().map(|g| g.1).sum::<usize>(), 3);
        const { assert!(!Row::WHOLE && <(u32, u32)>::WHOLE) };
    }
}
