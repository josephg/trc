//! What a table needs so that nothing in it is forgotten, and no number is used too long.
//!
//! Types, answers and other things that many share lie in tables, and go when nobody holds them any more. Whoever puts
//! something into such a table, or keeps it beside one, has to say what it holds: `Holds`. With `holds!` the compiler
//! sees to it that nothing is left out.
#![forbid(unsafe_code)]

mod generation;
pub use generation::Generation;

use std::{
    collections::HashMap,
    sync::{atomic::AtomicU8, Arc, OnceLock},
};

/// Something that may hold what is counted elsewhere. `T`: what is counted, an enum if there are several kinds.
///
/// For structs and enums it is written with `holds!`, and by hand only for the numbers that are counted.
pub trait Holds<T> {
    /// Each thing as often as it is held.
    fn each_held(&self, found: &mut dyn FnMut(T));
}

/// `Holds` for a struct or an enum. All fields have to be named, as in its declaration; which of them hold something
/// is decided by their types.
///
/// ```
/// use derust_holding::{holds, Holds};
/// #[derive(Clone, Copy, Debug, PartialEq)]
/// struct Type(u32);
/// // Whoever counts types, or types and more, can count this one.
/// impl<T: From<Type>> Holds<T> for Type {
///     fn each_held(&self, found: &mut dyn FnMut(T)) {
///         found((*self).into())
///     }
/// }
///
/// struct Signature { inputs: Box<[Type]>, output: Option<Type>, line: u32 }
/// holds! { impl<T: From<Type>> Holds<T> for struct Signature { inputs, output, line } }
/// enum Fact { Signature(Signature), Constant { of: Type, value: u32 }, Nothing }
/// holds! { impl Holds<Type> for enum Fact { Signature(signature), Constant { of, value }, Nothing } }
///
/// let signature = Signature { inputs: Box::new([Type(1), Type(2)]), output: Some(Type(1)), line: 7 };
/// let mut held = vec![];
/// Fact::Signature(signature).each_held(&mut |t| held.push(t));
/// assert_eq!(held, [Type(1), Type(2), Type(1)]);
/// ```
/// A field that is forgotten does not compile ("pattern requires `..`"):
/// ```compile_fail
/// use derust_holding::{holds, Holds};
/// struct Signature { line: u32, column: u32 }
/// holds! { impl Holds<u8> for struct Signature { line } }
/// ```
/// Neither does it if it is left out on purpose, or a variant is missing:
/// ```compile_fail
/// use derust_holding::{holds, Holds};
/// struct Signature { line: u32, column: u32 }
/// holds! { impl Holds<u8> for struct Signature { line, .. } }
/// ```
/// ```compile_fail,E0004
/// use derust_holding::{holds, Holds};
/// enum Fact { Constant(u32), Nothing }
/// holds! { impl Holds<u8> for enum Fact { Constant(value) } }
/// ```
/// And a field of a type for which nobody has said what it holds:
/// ```compile_fail,E0277
/// use derust_holding::{holds, Holds};
/// struct Type(u32);
/// struct Signature { output: Type }
/// holds! { impl Holds<u8> for struct Signature { output } }
/// ```
#[macro_export]
macro_rules! holds {
    (impl $(<$any:ident: $bound:path>)? Holds<$held:ty> for struct $name:ident { $($field:ident),* $(,)? }) => {
        $crate::holds! { @impl [$(<$any: $bound>)?] [$held] $name { $name { $($field),* } => [$($field)*] } }
    };
    (impl $(<$any:ident: $bound:path>)? Holds<$held:ty> for struct $name:ident($($part:ident),* $(,)?)) => {
        $crate::holds! { @impl [$(<$any: $bound>)?] [$held] $name { $name($($part),*) => [$($part)*] } }
    };
    (impl $(<$any:ident: $bound:path>)? Holds<$held:ty> for enum $name:ident {
        $($variant:ident $(($($part:ident),* $(,)?))? $({ $($field:ident),* $(,)? })?),* $(,)?
    }) => {
        $crate::holds! { @impl [$(<$any: $bound>)?] [$held] $name {
            $($name::$variant $(($($part),*))? $({ $($field),* })? => [$($($part)*)? $($($field)*)?])*
        } }
    };
    (@impl [$($any:tt)*] [$held:ty] $name:ident { $($pattern:pat => [$($field:ident)*])* }) => {
        impl $($any)* $crate::Holds<$held> for $name {
            fn each_held(&self, found: &mut dyn FnMut($held)) {
                let _ = &found;
                match self {
                    $($pattern => { $($crate::Holds::<$held>::each_held($field, found);)* })*
                }
            }
        }
    };
}

/// `Holds` for types that hold nothing, whatever is counted: names, places, numbers of what is not counted.
#[macro_export]
macro_rules! holds_nothing {
    ($($name:ty),* $(,)?) => {
        $(impl<T> $crate::Holds<T> for $name {
            #[inline]
            fn each_held(&self, _: &mut dyn FnMut(T)) {}
        })*
    };
}
holds_nothing!((), bool, char, u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize, str, String, AtomicU8);

/// Something that names what is counted and yet does not hold it: when that goes, it is forgotten here. Or its holding
/// is counted in another way. The field says how.
#[derive(Default, Debug)]
pub struct Weak<X>(pub X);
impl<T, X> Holds<T> for Weak<X> {
    fn each_held(&self, _: &mut dyn FnMut(T)) {}
}
impl<X> std::ops::Deref for Weak<X> {
    type Target = X;
    #[inline]
    fn deref(&self) -> &X {
        &self.0
    }
}
impl<X> std::ops::DerefMut for Weak<X> {
    #[inline]
    fn deref_mut(&mut self) -> &mut X {
        &mut self.0
    }
}

impl<T, X: Holds<T>> Holds<T> for [X] {
    fn each_held(&self, found: &mut dyn FnMut(T)) {
        self.iter().for_each(|x| x.each_held(found));
    }
}
impl<T, X: Holds<T>, const N: usize> Holds<T> for [X; N] {
    fn each_held(&self, found: &mut dyn FnMut(T)) {
        self.as_slice().each_held(found);
    }
}
impl<T, X: Holds<T>> Holds<T> for Vec<X> {
    fn each_held(&self, found: &mut dyn FnMut(T)) {
        self.as_slice().each_held(found);
    }
}
impl<T, X: Holds<T> + ?Sized> Holds<T> for Box<X> {
    fn each_held(&self, found: &mut dyn FnMut(T)) {
        (**self).each_held(found);
    }
}
impl<T, X: Holds<T>> Holds<T> for Option<X> {
    fn each_held(&self, found: &mut dyn FnMut(T)) {
        self.iter().for_each(|x| x.each_held(found));
    }
}
impl<T, X: Holds<T> + ?Sized> Holds<T> for &X {
    fn each_held(&self, found: &mut dyn FnMut(T)) {
        (**self).each_held(found);
    }
}
/// Each `Arc` holds for itself.
impl<T, X: Holds<T> + ?Sized> Holds<T> for Arc<X> {
    fn each_held(&self, found: &mut dyn FnMut(T)) {
        (**self).each_held(found);
    }
}
/// What is in it by now.
impl<T, X: Holds<T>> Holds<T> for OnceLock<X> {
    fn each_held(&self, found: &mut dyn FnMut(T)) {
        self.get().into_iter().for_each(|x| x.each_held(found));
    }
}
impl<T, K: Holds<T>, V: Holds<T>, S> Holds<T> for HashMap<K, V, S> {
    fn each_held(&self, found: &mut dyn FnMut(T)) {
        for (key, value) in self {
            key.each_held(found);
            value.each_held(found);
        }
    }
}
impl<T, A: Holds<T>, B: Holds<T>> Holds<T> for (A, B) {
    fn each_held(&self, found: &mut dyn FnMut(T)) {
        self.0.each_held(found);
        self.1.each_held(found);
    }
}
impl<T, A: Holds<T>, B: Holds<T>, C: Holds<T>> Holds<T> for (A, B, C) {
    fn each_held(&self, found: &mut dyn FnMut(T)) {
        self.0.each_held(found);
        self.1.each_held(found);
        self.2.each_held(found);
    }
}
