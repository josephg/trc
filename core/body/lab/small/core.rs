//! `core` in miniature, for tests that need no data from another machine: what the language knows, at the paths that it
//! has in the real one, and the bodies that the tests are about. `make.sh` has rustc read it, and keeps what it says.
#![no_core]
#![feature(
    no_core,
    lang_items,
    intrinsics,
    rustc_attrs,
    unboxed_closures,
    fundamental,
    auto_traits,
    negative_impls,
    freeze_impls
)]
#![feature(arbitrary_self_types, const_trait_impl)]
#![allow(internal_features, unused, incomplete_features)]

pub mod marker {
    #[lang = "pointee_sized"]
    pub trait PointeeSized {}
    #[lang = "meta_sized"]
    pub trait MetaSized: PointeeSized {}
    #[lang = "sized"]
    #[fundamental]
    pub trait Sized: MetaSized {}
    #[lang = "copy"]
    pub trait Copy: crate::clone::Clone {}
    #[lang = "unsize"]
    pub trait Unsize<T: PointeeSized>: PointeeSized {}
    #[lang = "legacy_receiver"]
    pub trait LegacyReceiver {}
    impl<T: PointeeSized> LegacyReceiver for &T {}
    impl<T: PointeeSized> LegacyReceiver for &mut T {}
    #[lang = "freeze"]
    pub unsafe auto trait Freeze {}
    #[lang = "sync"]
    pub unsafe auto trait Sync {}
    #[lang = "tuple_trait"]
    pub trait Tuple {}
    #[lang = "destruct"]
    pub trait Destruct: PointeeSized {}
    #[lang = "phantom_data"]
    pub struct PhantomData<T: PointeeSized>;

    macro_rules! copies {
        ($($ty:ty)*) => { $(
            impl Copy for $ty {}
            impl crate::clone::Clone for $ty { fn clone(&self) -> $ty { *self } }
        )* };
    }
    copies! { u8 i32 u32 u64 usize isize bool char f64 }
    impl<T: PointeeSized> Copy for &T {}
    impl<T: PointeeSized> Copy for *const T {}
    impl<T: PointeeSized> crate::clone::Clone for *const T {
        fn clone(&self) -> Self {
            *self
        }
    }
    impl<T: PointeeSized> crate::clone::Clone for &T {
        fn clone(&self) -> Self {
            *self
        }
    }
}
pub mod cell {
    #[lang = "unsafe_cell"]
    pub struct UnsafeCell<T> {
        value: T,
    }
    impl<T> !crate::marker::Freeze for UnsafeCell<T> {}
    pub struct Cell<T> {
        value: UnsafeCell<T>,
    }
    impl<T> Cell<T> {
        pub const fn new(value: T) -> Cell<T> {
            Cell { value: UnsafeCell { value } }
        }
    }
}
pub mod clone {
    #[lang = "clone"]
    pub trait Clone: crate::marker::Sized {
        fn clone(&self) -> Self;
    }
}
pub mod ffi {
    pub mod c_str {
        #[lang = "CStr"]
        pub struct CStr([u8]);
    }
}
pub mod default {
    pub trait Default: crate::marker::Sized {
        fn default() -> Self;
    }
}
pub mod convert {
    pub trait From<T>: crate::marker::Sized {
        fn from(value: T) -> Self;
    }
    impl<T> From<T> for T {
        fn from(value: T) -> T {
            value
        }
    }
}
pub mod cmp {
    use crate::marker::PointeeSized;
    #[lang = "eq"]
    pub trait PartialEq<Rhs: PointeeSized = Self>: PointeeSized {
        fn eq(&self, other: &Rhs) -> bool;
        fn ne(&self, other: &Rhs) -> bool {
            !self.eq(other)
        }
    }
    pub enum Ordering {
        Less,
        Equal,
        Greater,
    }
    #[lang = "partial_ord"]
    pub trait PartialOrd<Rhs: PointeeSized = Self>: PartialEq<Rhs> + PointeeSized {
        fn partial_cmp(&self, other: &Rhs) -> crate::option::Option<Ordering>;
        fn lt(&self, other: &Rhs) -> bool;
        fn le(&self, other: &Rhs) -> bool;
        fn gt(&self, other: &Rhs) -> bool;
        fn ge(&self, other: &Rhs) -> bool;
    }
    macro_rules! compares {
        ($($ty:ty)*) => { $(
            impl PartialEq for $ty { fn eq(&self, other: &$ty) -> bool { *self == *other } }
            impl PartialOrd for $ty {
                fn partial_cmp(&self, other: &$ty) -> crate::option::Option<Ordering> { crate::option::Option::None }
                fn lt(&self, other: &$ty) -> bool { *self < *other }
                fn le(&self, other: &$ty) -> bool { *self <= *other }
                fn gt(&self, other: &$ty) -> bool { *self > *other }
                fn ge(&self, other: &$ty) -> bool { *self >= *other }
            }
        )* };
    }
    compares! { u8 i32 u32 u64 usize isize bool char f64 }
    impl PartialEq for str {
        fn eq(&self, other: &str) -> bool {
            true
        }
    }
}
pub mod option {
    #[lang = "Option"]
    pub enum Option<T> {
        #[lang = "None"]
        None,
        #[lang = "Some"]
        Some(T),
    }
}
pub mod result {
    pub enum Result<T, E> {
        #[lang = "Ok"]
        Ok(T),
        #[lang = "Err"]
        Err(E),
    }
}
pub mod fmt {
    macro_rules! formats { ($($tr:ident)*) => { $(pub trait $tr {} )* }; }
    formats! { Display Debug LowerHex UpperHex Octal Binary Pointer LowerExp UpperExp }
    #[lang = "format_arguments"]
    pub struct Arguments<'a> {
        pieces: &'a str,
    }
    pub mod rt {
        #[lang = "format_argument"]
        pub struct Argument<'a> {
            shown: &'a (),
        }
    }
}
pub mod mem {
    pub mod manually_drop {
        #[lang = "manually_drop"]
        pub struct ManuallyDrop<T> {
            value: T,
        }
    }
}
pub mod iter {
    pub mod traits {
        pub mod iterator {
            #[lang = "iterator"]
            pub trait Iterator {
                type Item;
                #[lang = "next"]
                fn next(&mut self) -> crate::option::Option<Self::Item>;
            }
        }
        pub mod collect {
            use super::iterator::Iterator;
            pub trait IntoIterator {
                type Item;
                type IntoIter: Iterator<Item = Self::Item>;
                #[lang = "into_iter"]
                fn into_iter(self) -> Self::IntoIter;
            }
            impl<I: Iterator> IntoIterator for I {
                type Item = I::Item;
                type IntoIter = I;
                fn into_iter(self) -> I {
                    self
                }
            }
        }
    }
}
pub mod ops;
/// What `async` is made of; the reader looks these up by name.
pub mod future {
    pub mod future {
        pub trait Future {
            type Output;
            fn poll(
                self: crate::pin::Pin<&mut Self>,
                cx: &mut crate::task::wake::Context<'_>,
            ) -> crate::task::poll::Poll<Self::Output>;
        }
    }
    pub mod into_future {
        pub trait IntoFuture {
            type Output;
            type IntoFuture: crate::future::future::Future<Output = Self::Output>;
            fn into_future(self) -> Self::IntoFuture;
        }
    }
}
pub mod task {
    pub mod poll {
        pub enum Poll<T> {
            Ready(T),
            Pending,
        }
    }
    pub mod wake {
        pub struct Context<'a> {
            waker: &'a (),
        }
    }
}
pub mod pin {
    pub struct Pin<P> {
        pointer: P,
    }
    impl<P: crate::ops::deref::Deref> crate::ops::deref::Deref for Pin<P> {
        type Target = P::Target;
        fn deref(&self) -> &P::Target {
            &*self.pointer
        }
    }
    impl<P: crate::marker::LegacyReceiver> crate::marker::LegacyReceiver for Pin<P> {}
}

/// What the programs are about: in the program that rustc runs these print when they are dropped.
pub mod values {
    pub struct R(pub i32);
    impl crate::ops::drop::Drop for R {
        fn drop(&mut self) {}
    }
    pub fn make(n: i32) -> R {
        R(n)
    }
    /// Where a panic may be asked for.
    pub fn step() {}
}
pub mod forever;
pub mod names;
pub mod programs;
pub mod told;
