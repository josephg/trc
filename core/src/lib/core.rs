#![feature(min_specialization)]
// Our own small core: a stand-in for Rust's until that can be compiled (docs/design/core.md). Names, signatures and `lang` names are those of the
// real one, so that the compiler knows nothing that is true of this one only. Compiled on demand: what a program does not use costs reading only.
#![feature(min_specialization)]
pub mod ops {
    pub use crate::{range_::*, try_::*};
    macro_rules! binary { ($($l:literal $L:literal $T:ident $f:ident $A:ident $g:ident $o:tt $p:tt [$($t:ty)*])*) => { $(
        #[lang = $l] pub const trait $T<Rhs = Self> { type Output; fn $f(self, rhs: Rhs) -> Self::Output; }
        #[lang = $L] pub const trait $A<Rhs = Self> { fn $g(&mut self, rhs: Rhs); }
        $(
            impl $T for $t { type Output = $t; #[inline] #[track_caller] #[rustc_inherit_overflow_checks] fn $f(self, rhs: $t) -> $t { self $o rhs } }
            impl $T<&$t> for $t { type Output = $t; #[inline] #[track_caller] #[rustc_inherit_overflow_checks] fn $f(self, rhs: &$t) -> $t { self $o *rhs } }
            impl $T<$t> for &$t { type Output = $t; #[inline] #[track_caller] #[rustc_inherit_overflow_checks] fn $f(self, rhs: $t) -> $t { *self $o rhs } }
            impl $T<&$t> for &$t { type Output = $t; #[inline] #[track_caller] #[rustc_inherit_overflow_checks] fn $f(self, rhs: &$t) -> $t { *self $o *rhs } }
            impl $A for $t { #[inline] #[track_caller] #[rustc_inherit_overflow_checks] fn $g(&mut self, rhs: $t) { *self $p rhs } }
            impl $A<&$t> for $t { #[inline] #[track_caller] #[rustc_inherit_overflow_checks] fn $g(&mut self, rhs: &$t) { *self $p *rhs } }
        )* )* } }
    binary! {
        "add" "add_assign" Add add AddAssign add_assign + += [i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64]
        "sub" "sub_assign" Sub sub SubAssign sub_assign - -= [i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64]
        "mul" "mul_assign" Mul mul MulAssign mul_assign * *= [i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64]
        "div" "div_assign" Div div DivAssign div_assign / /= [i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64]
        "rem" "rem_assign" Rem rem RemAssign rem_assign % %= [i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64]
        "bitand" "bitand_assign" BitAnd bitand BitAndAssign bitand_assign & &= [bool i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize]
        "bitor" "bitor_assign" BitOr bitor BitOrAssign bitor_assign | |= [bool i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize]
        "bitxor" "bitxor_assign" BitXor bitxor BitXorAssign bitxor_assign ^ ^= [bool i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize]
    }
    // Shifts take integers of every type.
    #[lang = "shl"] pub const trait Shl<Rhs = Self> { type Output; fn shl(self, rhs: Rhs) -> Self::Output; }
    #[lang = "shr"] pub const trait Shr<Rhs = Self> { type Output; fn shr(self, rhs: Rhs) -> Self::Output; }
    #[lang = "shl_assign"] pub const trait ShlAssign<Rhs = Self> { fn shl_assign(&mut self, rhs: Rhs); }
    #[lang = "shr_assign"] pub const trait ShrAssign<Rhs = Self> { fn shr_assign(&mut self, rhs: Rhs); }
    mod by { pub trait Amount: Copy {} /* or a reference to one */ pub trait Any {} }
    use self::by::Amount;
    macro_rules! shifts { ($($t:ident [$($r:ident)*])*) => { $(
        impl Amount for $t {} impl by::Any for $t {} impl by::Any for &$t {}
        impl<R: Amount> Shl<&R> for $t where $t: Shl<R, Output = $t> { type Output = $t; #[inline] #[track_caller] fn shl(self, rhs: &R) -> $t { Shl::shl(self, *rhs) } }
        impl<R: Amount> Shr<&R> for $t where $t: Shr<R, Output = $t> { type Output = $t; #[inline] #[track_caller] fn shr(self, rhs: &R) -> $t { Shr::shr(self, *rhs) } }
        impl<R: by::Any> Shl<R> for &$t where $t: Shl<R, Output = $t> { type Output = $t; #[inline] #[track_caller] fn shl(self, rhs: R) -> $t { Shl::shl(*self, rhs) } }
        impl<R: by::Any> Shr<R> for &$t where $t: Shr<R, Output = $t> { type Output = $t; #[inline] #[track_caller] fn shr(self, rhs: R) -> $t { Shr::shr(*self, rhs) } }
        impl<R: Amount> ShlAssign<&R> for $t where $t: ShlAssign<R> { #[inline] #[track_caller] fn shl_assign(&mut self, rhs: &R) { ShlAssign::shl_assign(self, *rhs) } }
        impl<R: Amount> ShrAssign<&R> for $t where $t: ShrAssign<R> { #[inline] #[track_caller] fn shr_assign(&mut self, rhs: &R) { ShrAssign::shr_assign(self, *rhs) } }
        $(
        impl Shl<$r> for $t { type Output = $t; #[inline] #[track_caller] #[rustc_inherit_overflow_checks] fn shl(self, rhs: $r) -> $t { self << rhs } }
        impl Shr<$r> for $t { type Output = $t; #[inline] #[track_caller] #[rustc_inherit_overflow_checks] fn shr(self, rhs: $r) -> $t { self >> rhs } }
        impl ShlAssign<$r> for $t { #[inline] #[track_caller] #[rustc_inherit_overflow_checks] fn shl_assign(&mut self, rhs: $r) { *self <<= rhs } }
        impl ShrAssign<$r> for $t { #[inline] #[track_caller] #[rustc_inherit_overflow_checks] fn shr_assign(&mut self, rhs: $r) { *self >>= rhs } }
    )* )* } }
    shifts! {
        i8 [i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize]
        i16 [i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize]
        i32 [i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize]
        i64 [i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize]
        i128 [i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize]
        isize [i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize]
        u8 [i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize]
        u16 [i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize]
        u32 [i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize]
        u64 [i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize]
        u128 [i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize]
        usize [i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize]
    }
    // Of closures and the like the compiler knows how to call them, as of references to them. The impls below are for what a program implements them for.
    #[lang = "fn_once"] pub const trait FnOnce<Args> { type Output; extern "rust-call" fn call_once(self, args: Args) -> Self::Output; }
    #[lang = "fn_mut"] pub const trait FnMut<Args>: FnOnce<Args> { extern "rust-call" fn call_mut(&mut self, args: Args) -> Self::Output; }
    #[lang = "fn"] pub const trait Fn<Args>: FnMut<Args> { extern "rust-call" fn call(&self, args: Args) -> Self::Output; }
    impl<A, F: ?Sized + Fn<A>> Fn<A> for &F { extern "rust-call" fn call(&self, args: A) -> F::Output { (**self).call(args) } }
    impl<A, F: ?Sized + Fn<A>> FnMut<A> for &F { extern "rust-call" fn call_mut(&mut self, args: A) -> F::Output { (**self).call(args) } }
    impl<A, F: ?Sized + Fn<A>> FnOnce<A> for &F { type Output = F::Output; extern "rust-call" fn call_once(self, args: A) -> F::Output { (*self).call(args) } }
    impl<A, F: ?Sized + FnMut<A>> FnMut<A> for &mut F { extern "rust-call" fn call_mut(&mut self, args: A) -> F::Output { (*self).call_mut(args) } }
    impl<A, F: ?Sized + FnMut<A>> FnOnce<A> for &mut F { type Output = F::Output; extern "rust-call" fn call_once(self, args: A) -> F::Output { (*self).call_mut(args) } }
    // What `rustc` makes of a closure type is here what they say. A plain `Fn` bound of a closure that gives futures would do.
    #[lang = "async_fn_once"] pub trait AsyncFnOnce<Args>: FnOnce<Args, Output: Future<Output = <Self as AsyncFnOnce<Args>>::Output>> { type Output; }
    #[lang = "async_fn_mut"] pub trait AsyncFnMut<Args>: AsyncFnOnce<Args> + FnMut<Args> {}
    #[lang = "async_fn"] pub trait AsyncFn<Args>: AsyncFnMut<Args> + Fn<Args> {}
    impl<A, F: ?Sized + FnOnce<A, Output: Future>> AsyncFnOnce<A> for F { type Output = <<F as FnOnce<A>>::Output as Future>::Output; }
    impl<A, F: ?Sized + FnMut<A, Output: Future>> AsyncFnMut<A> for F {}
    impl<A, F: ?Sized + Fn<A, Output: Future>> AsyncFn<A> for F {}
    use crate::future::Future;
    #[lang = "fn_ptr_trait"] pub trait FnPtr: Copy { fn addr(self) -> usize; }
    #[lang = "drop"] pub const trait Drop { fn drop(&mut self); }
    #[lang = "neg"] pub const trait Neg { type Output; fn neg(self) -> Self::Output; }
    #[lang = "not"] pub const trait Not { type Output; fn not(self) -> Self::Output; }
    macro_rules! unary { ($($T:ident $f:ident $o:tt [$($t:ty)*])*) => { $($(
        impl $T for $t { type Output = $t; #[inline] #[track_caller] #[rustc_inherit_overflow_checks] fn $f(self) -> $t { $o self } }
        impl $T for &$t { type Output = $t; #[inline] #[track_caller] #[rustc_inherit_overflow_checks] fn $f(self) -> $t { $o *self } } )*)* } }
    unary! { Neg neg - [i8 i16 i32 i64 i128 isize f32 f64] Not not ! [bool i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize] }

    #[lang = "index"] pub const trait Index<Idx> { type Output: ?Sized; #[track_caller] fn index(&self, index: Idx) -> &Self::Output; }
    #[lang = "index_mut"] pub const trait IndexMut<Idx>: Index<Idx> { #[track_caller] fn index_mut(&mut self, index: Idx) -> &mut Self::Output; }
    #[lang = "coerce_unsized"] pub trait CoerceUnsized<T: ?Sized> {}
    #[lang = "dispatch_from_dyn"] pub trait DispatchFromDyn<T> {}
    impl<'a, T: ?Sized + Unsize<U>, U: ?Sized> CoerceUnsized<&'a mut U> for &'a mut T {} impl<'a, 'b: 'a, T: ?Sized + Unsize<U>, U: ?Sized> CoerceUnsized<&'a U> for &'b mut T {}
    impl<'a, T: ?Sized + Unsize<U>, U: ?Sized> CoerceUnsized<*mut U> for &'a mut T {} impl<'a, T: ?Sized + Unsize<U>, U: ?Sized> CoerceUnsized<*const U> for &'a mut T {}
    impl<'a, 'b: 'a, T: ?Sized + Unsize<U>, U: ?Sized> CoerceUnsized<&'a U> for &'b T {} impl<'a, T: ?Sized + Unsize<U>, U: ?Sized> CoerceUnsized<*const U> for &'a T {}
    impl<T: ?Sized + Unsize<U>, U: ?Sized> CoerceUnsized<*mut U> for *mut T {} impl<T: ?Sized + Unsize<U>, U: ?Sized> CoerceUnsized<*const U> for *mut T {} impl<T: ?Sized + Unsize<U>, U: ?Sized> CoerceUnsized<*const U> for *const T {}
    #[lang = "legacy_receiver"] pub trait LegacyReceiver {} impl<T: ?Sized> LegacyReceiver for &T {} impl<T: ?Sized> LegacyReceiver for &mut T {}
    impl<'a, T: ?Sized + Unsize<U>, U: ?Sized> DispatchFromDyn<&'a U> for &'a T {} impl<'a, T: ?Sized + Unsize<U>, U: ?Sized> DispatchFromDyn<&'a mut U> for &'a mut T {}
    impl<T: ?Sized + Unsize<U>, U: ?Sized> DispatchFromDyn<*const U> for *const T {} impl<T: ?Sized + Unsize<U>, U: ?Sized> DispatchFromDyn<*mut U> for *mut T {}
    use super::marker::Unsize;
    #[lang = "deref"] pub const trait Deref { type Target: ?Sized; fn deref(&self) -> &Self::Target; }
    #[lang = "deref_mut"] pub const trait DerefMut: Deref { fn deref_mut(&mut self) -> &mut Self::Target; }
    impl<T: ?Sized> Deref for &T { type Target = T; #[inline] fn deref(&self) -> &T { *self } }
    impl<T: ?Sized> Deref for &mut T { type Target = T; #[inline] fn deref(&self) -> &T { *self } }
    impl<T: ?Sized> DerefMut for &mut T { #[inline] fn deref_mut(&mut self) -> &mut T { *self } }


    #[lang = "RangeFull"] #[derive(Copy, Clone, PartialEq, Eq, Hash)] pub struct RangeFull;
    #[lang = "Range"] #[derive(Clone, PartialEq, Eq, Hash)] pub struct Range<Idx> { pub start: Idx, pub end: Idx }
    #[lang = "RangeFrom"] #[derive(Clone, PartialEq, Eq, Hash)] pub struct RangeFrom<Idx> { pub start: Idx }
    #[lang = "RangeTo"] #[derive(Copy, Clone, PartialEq, Eq, Hash)] pub struct RangeTo<Idx> { pub end: Idx }
    #[lang = "RangeInclusive"] #[derive(Clone, PartialEq, Eq, Hash)] pub struct RangeInclusive<Idx> { pub start: Idx, pub end: Idx, pub exhausted: bool }
    #[lang = "RangeToInclusive"] #[derive(Copy, Clone, PartialEq, Eq, Hash)] pub struct RangeToInclusive<Idx> { pub end: Idx }
    use super::fmt::{Debug, Formatter};
    impl Debug for RangeFull { fn fmt(&self, f: &mut Formatter<'_>) -> super::fmt::Result { f.write_str("..") } }
    impl<Idx: Debug> Debug for Range<Idx> { fn fmt(&self, f: &mut Formatter<'_>) -> super::fmt::Result { self.start.fmt(f)?; f.write_str("..")?; self.end.fmt(f) } }
    impl<Idx: Debug> Debug for RangeFrom<Idx> { fn fmt(&self, f: &mut Formatter<'_>) -> super::fmt::Result { self.start.fmt(f)?; f.write_str("..") } }
    impl<Idx: Debug> Debug for RangeTo<Idx> { fn fmt(&self, f: &mut Formatter<'_>) -> super::fmt::Result { f.write_str("..")?; self.end.fmt(f) } }
    impl<Idx: Debug> Debug for RangeInclusive<Idx> { fn fmt(&self, f: &mut Formatter<'_>) -> super::fmt::Result { self.start.fmt(f)?; f.write_str("..=")?; self.end.fmt(f)?; if self.exhausted { f.write_str(" (exhausted)")?; } Ok(()) } }
    impl<Idx: Debug> Debug for RangeToInclusive<Idx> { fn fmt(&self, f: &mut Formatter<'_>) -> super::fmt::Result { f.write_str("..=")?; self.end.fmt(f) } }
    macro_rules! contains { ($($R:ident $self:ident $x:ident $e:expr;)*) => { $(impl<Idx: PartialOrd<Idx>> $R<Idx> { #[inline] pub fn contains<U: ?Sized + PartialOrd<Idx>>(&$self, $x: &U) -> bool where Idx: PartialOrd<U> { $e } })* } }
    contains! {
        Range self x self.start <= *x && *x < self.end; RangeFrom self x self.start <= *x; RangeTo self x *x < self.end; RangeToInclusive self x *x <= self.end;
        RangeInclusive self x self.start <= *x && if self.exhausted { *x < self.end } else { *x <= self.end };
    }
    impl<Idx: PartialOrd<Idx>> Range<Idx> { #[inline] pub fn is_empty(&self) -> bool { !(self.start < self.end) } }
    impl<Idx: PartialOrd<Idx>> RangeInclusive<Idx> { #[inline] pub fn is_empty(&self) -> bool { self.exhausted || !(self.start <= self.end) } }
    impl<Idx> RangeInclusive<Idx> {
        #[inline] pub const fn new(start: Idx, end: Idx) -> Self { RangeInclusive { start, end, exhausted: false } } #[inline] pub const fn start(&self) -> &Idx { &self.start } #[inline] pub const fn end(&self) -> &Idx { &self.end }
        #[inline] pub fn into_inner(self) -> (Idx, Idx) { (self.start, self.end) }
    }
}
pub mod cmp {
    use self::Ordering::*;
    #[lang = "partial_eq"] pub const trait PartialEq<Rhs: ?Sized = Self> { fn eq(&self, other: &Rhs) -> bool; #[inline] fn ne(&self, other: &Rhs) -> bool { !self.eq(other) } }
    #[lang = "eq"] pub const trait Eq: PartialEq {}
    #[lang = "Ordering"] #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)] #[repr(i8)] pub enum Ordering { Less = -1, Equal = 0, Greater = 1 }
    #[inline] pub fn min_by<T, F: FnOnce(&T, &T) -> Ordering>(v1: T, v2: T, compare: F) -> T { if compare(&v2, &v1).is_lt() { v2 } else { v1 } }
    #[inline] pub fn min_by_key<T, F: FnMut(&T) -> K, K: Ord>(v1: T, v2: T, mut f: F) -> T { if f(&v2) < f(&v1) { v2 } else { v1 } }
    #[inline] pub fn max_by<T, F: FnOnce(&T, &T) -> Ordering>(v1: T, v2: T, compare: F) -> T { if compare(&v2, &v1).is_lt() { v1 } else { v2 } }
    #[inline] pub fn max_by_key<T, F: FnMut(&T) -> K, K: Ord>(v1: T, v2: T, mut f: F) -> T { if f(&v2) < f(&v1) { v1 } else { v2 } }
    impl Ordering {
        #[inline] pub const fn reverse(self) -> Ordering { match self { Less => Greater, Equal => Equal, Greater => Less } }
        #[inline] pub const fn then(self, o: Ordering) -> Ordering { match self { Equal => o, _ => self } }
        #[inline] pub fn then_with<F: FnOnce() -> Ordering>(self, f: F) -> Ordering { match self { Equal => f(), _ => self } }
        #[inline] pub const fn is_eq(self) -> bool { self as i8 == 0 } #[inline] pub const fn is_ne(self) -> bool { self as i8 != 0 }
        #[inline] pub const fn is_lt(self) -> bool { (self as i8) < 0 } #[inline] pub const fn is_gt(self) -> bool { self as i8 > 0 }
        #[inline] pub const fn is_le(self) -> bool { self as i8 <= 0 } #[inline] pub const fn is_ge(self) -> bool { self as i8 >= 0 }
    }
    use super::ops::FnPtr;
    impl<F: FnPtr> PartialEq for F { #[inline] fn eq(&self, other: &F) -> bool { self.addr() == other.addr() } }
    impl<F: FnPtr> Eq for F {}
    impl<F: FnPtr> PartialOrd for F { #[inline] fn partial_cmp(&self, other: &F) -> Option<Ordering> { self.addr().partial_cmp(&other.addr()) } }
    impl<F: FnPtr> Ord for F { #[inline] fn cmp(&self, other: &F) -> Ordering { self.addr().cmp(&other.addr()) } }
    #[lang = "partial_ord"] pub const trait PartialOrd<Rhs: ?Sized = Self>: PartialEq<Rhs> {
        fn partial_cmp(&self, other: &Rhs) -> Option<Ordering>;
        #[inline] fn lt(&self, other: &Rhs) -> bool { match self.partial_cmp(other) { Some(Less) => true, _ => false } }
        #[inline] fn le(&self, other: &Rhs) -> bool { match self.partial_cmp(other) { Some(Less | Equal) => true, _ => false } }
        #[inline] fn gt(&self, other: &Rhs) -> bool { match self.partial_cmp(other) { Some(Greater) => true, _ => false } }
        #[inline] fn ge(&self, other: &Rhs) -> bool { match self.partial_cmp(other) { Some(Greater | Equal) => true, _ => false } }
    }
    #[lang = "Ord"] pub const trait Ord: Eq + PartialOrd {
        fn cmp(&self, other: &Self) -> Ordering;
        #[inline] fn max(self, other: Self) -> Self where Self: Sized { if other < self { self } else { other } }
        #[inline] fn min(self, other: Self) -> Self where Self: Sized { if other < self { other } else { self } }
        #[inline] fn clamp(self, min: Self, max: Self) -> Self where Self: Sized { assert!(min <= max); if self < min { min } else if self > max { max } else { self } }
    }
    #[inline] pub fn max<T: Ord>(a: T, b: T) -> T { a.max(b) }
    #[inline] pub fn min<T: Ord>(a: T, b: T) -> T { a.min(b) }
    macro_rules! ints { ($($t:ty)*) => { $(
        impl PartialEq for $t { #[inline] fn eq(&self, o: &$t) -> bool { *self == *o } #[inline] fn ne(&self, o: &$t) -> bool { *self != *o } }
        impl Eq for $t {}
        impl PartialOrd for $t {
            #[inline] fn partial_cmp(&self, o: &$t) -> Option<Ordering> { Some(if *self < *o { Less } else if *self == *o { Equal } else { Greater }) }
            #[inline] fn lt(&self, o: &$t) -> bool { *self < *o } #[inline] fn le(&self, o: &$t) -> bool { *self <= *o }
            #[inline] fn gt(&self, o: &$t) -> bool { *self > *o } #[inline] fn ge(&self, o: &$t) -> bool { *self >= *o }
        }
        impl Ord for $t { #[inline] fn cmp(&self, o: &$t) -> Ordering { if *self < *o { Less } else if *self == *o { Equal } else { Greater } } #[inline] fn max(self, o: $t) -> $t { if self > o { self } else { o } } #[inline] fn min(self, o: $t) -> $t { if self > o { o } else { self } } }
    )* } }
    ints! { bool char i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize }
    macro_rules! floats { ($($t:ty)*) => { $(
        impl PartialEq for $t { #[inline] fn eq(&self, o: &$t) -> bool { *self == *o } #[inline] fn ne(&self, o: &$t) -> bool { *self != *o } }
        impl PartialOrd for $t {
            #[inline] fn partial_cmp(&self, o: &$t) -> Option<Ordering> { if *self < *o { Some(Less) } else if *self == *o { Some(Equal) } else if *self > *o { Some(Greater) } else { None } }
            #[inline] fn lt(&self, o: &$t) -> bool { *self < *o } #[inline] fn le(&self, o: &$t) -> bool { *self <= *o }
            #[inline] fn gt(&self, o: &$t) -> bool { *self > *o } #[inline] fn ge(&self, o: &$t) -> bool { *self >= *o }
        }
    )* } }
    floats! { f32 f64 }
    impl PartialEq for () { #[inline] fn eq(&self, _: &()) -> bool { true } }
    impl Eq for () {}
    impl PartialOrd for () { #[inline] fn partial_cmp(&self, _: &()) -> Option<Ordering> { Some(Equal) } }
    impl Ord for () { #[inline] fn cmp(&self, _: &()) -> Ordering { Equal } }
    impl<A: ?Sized + PartialEq<B>, B: ?Sized> PartialEq<&B> for &A { #[inline] fn eq(&self, o: &&B) -> bool { PartialEq::eq(*self, *o) } }
    impl<A: ?Sized + PartialEq<B>, B: ?Sized> PartialEq<&mut B> for &mut A { #[inline] fn eq(&self, o: &&mut B) -> bool { PartialEq::eq(&**self, &**o) } }
    impl<A: ?Sized + Eq> Eq for &A {}
    impl<A: ?Sized + PartialEq<B>, B: ?Sized> PartialEq<&mut B> for &A { #[inline] fn eq(&self, o: &&mut B) -> bool { PartialEq::eq(*self, &**o) } }
    impl<A: ?Sized + PartialEq<B>, B: ?Sized> PartialEq<&B> for &mut A { #[inline] fn eq(&self, o: &&B) -> bool { PartialEq::eq(&**self, *o) } }
    impl<A: ?Sized + Eq> Eq for &mut A {}
    impl<A: ?Sized + PartialOrd<B>, B: ?Sized> PartialOrd<&B> for &A { #[inline] fn partial_cmp(&self, o: &&B) -> Option<Ordering> { PartialOrd::partial_cmp(*self, *o) } }
    impl<A: ?Sized + Ord> Ord for &A { #[inline] fn cmp(&self, o: &Self) -> Ordering { Ord::cmp(*self, *o) } }
    impl<A: ?Sized + PartialOrd<B>, B: ?Sized> PartialOrd<&mut B> for &mut A { #[inline] fn partial_cmp(&self, o: &&mut B) -> Option<Ordering> { PartialOrd::partial_cmp(&**self, &**o) } }
    impl<A: ?Sized + Ord> Ord for &mut A { #[inline] fn cmp(&self, o: &Self) -> Ordering { Ord::cmp(&**self, &**o) } }
    impl PartialEq for str { fn eq(&self, o: &str) -> bool { *self.as_bytes() == *o.as_bytes() } fn ne(&self, o: &str) -> bool { !(*self.as_bytes() == *o.as_bytes()) } }
    impl Eq for str {}
    impl PartialOrd for str { fn lt(&self, o: &str) -> bool { *self.as_bytes() < *o.as_bytes() } fn le(&self, o: &str) -> bool { *self.as_bytes() <= *o.as_bytes() } fn gt(&self, o: &str) -> bool { *self.as_bytes() > *o.as_bytes() } fn ge(&self, o: &str) -> bool { *self.as_bytes() >= *o.as_bytes() } fn partial_cmp(&self, o: &str) -> Option<Ordering> { Some(self.as_bytes().cmp(o.as_bytes())) } }
    impl<A: PartialEq<B>, B> PartialEq<[B]> for [A] {
        fn eq(&self, o: &[B]) -> bool { if self.len() != o.len() { return false; } for i in 0..self.len() { if self[i] != o[i] { return false; } } true }
        fn ne(&self, o: &[B]) -> bool { !PartialEq::eq(self, o) }
    }
    impl<A: Eq> Eq for [A] {}
    impl<A: PartialOrd> PartialOrd for [A] {
        fn partial_cmp(&self, o: &[A]) -> Option<Ordering> { let n = if self.len() < o.len() { self.len() } else { o.len() }; for i in 0..n { match self[i].partial_cmp(&o[i]) { Some(Equal) => {} x => return x } } self.len().partial_cmp(&o.len()) }
        fn lt(&self, o: &[A]) -> bool { matches!(PartialOrd::partial_cmp(self, o), Some(Less)) } fn le(&self, o: &[A]) -> bool { matches!(PartialOrd::partial_cmp(self, o), Some(Less | Equal)) }
        fn gt(&self, o: &[A]) -> bool { matches!(PartialOrd::partial_cmp(self, o), Some(Greater)) } fn ge(&self, o: &[A]) -> bool { matches!(PartialOrd::partial_cmp(self, o), Some(Greater | Equal)) }
    }
    impl<A: Ord> Ord for [A] { fn cmp(&self, o: &[A]) -> Ordering { let n = if self.len() < o.len() { self.len() } else { o.len() }; for i in 0..n { match self[i].cmp(&o[i]) { Equal => {} x => return x } } self.len().cmp(&o.len()) } }
    impl Ord for str { #[inline] fn cmp(&self, o: &str) -> Ordering { Ord::cmp(self.as_bytes(), o.as_bytes()) } }
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[repr(transparent)] pub struct Reverse<T>(pub T);
    impl<T: PartialOrd> PartialOrd for Reverse<T> { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { o.0.partial_cmp(&self.0) } }
    impl<T: Ord> Ord for Reverse<T> { fn cmp(&self, o: &Self) -> Ordering { o.0.cmp(&self.0) } }
}
pub mod convert {
    #[lang = "From"] pub const trait From<T> { fn from(value: T) -> Self; }
    pub const trait Into<T> { fn into(self) -> T; }
    pub const trait AsRef<T: ?Sized> { fn as_ref(&self) -> &T; }
    pub const trait AsMut<T: ?Sized> { fn as_mut(&mut self) -> &mut T; }
    impl<T: ?Sized + AsRef<U>, U: ?Sized> AsRef<U> for &T { #[inline] fn as_ref(&self) -> &U { <T as AsRef<U>>::as_ref(*self) } }
    impl<T: ?Sized + AsRef<U>, U: ?Sized> AsRef<U> for &mut T { #[inline] fn as_ref(&self) -> &U { <T as AsRef<U>>::as_ref(*self) } }
    impl<T: ?Sized + AsMut<U>, U: ?Sized> AsMut<U> for &mut T { #[inline] fn as_mut(&mut self) -> &mut U { (*self).as_mut() } }
    impl<T> AsRef<[T]> for [T] { #[inline(always)] fn as_ref(&self) -> &[T] { self } }
    impl<T> AsMut<[T]> for [T] { #[inline(always)] fn as_mut(&mut self) -> &mut [T] { self } }
    impl AsRef<str> for str { #[inline(always)] fn as_ref(&self) -> &str { self } }
    impl AsMut<str> for str { #[inline(always)] fn as_mut(&mut self) -> &mut str { self } }
    impl<T, const N: usize> crate::borrow::Borrow<[T]> for [T; N] { fn borrow(&self) -> &[T] { self } } impl<T, const N: usize> crate::borrow::BorrowMut<[T]> for [T; N] { fn borrow_mut(&mut self) -> &mut [T] { self } }
    impl<T, const N: usize> AsRef<[T]> for [T; N] { #[inline] fn as_ref(&self) -> &[T] { self } }
    impl<T, const N: usize> AsMut<[T]> for [T; N] { #[inline] fn as_mut(&mut self) -> &mut [T] { self } }
    impl<T> From<T> for T { #[inline] fn from(t: T) -> T { t } }
    impl<T, U: From<T>> Into<U> for T { #[inline] fn into(self) -> U { U::from(self) } }
    pub const trait TryFrom<T>: Sized { type Error; fn try_from(value: T) -> Result<Self, Self::Error>; }
    pub const trait TryInto<T>: Sized { type Error; fn try_into(self) -> Result<T, Self::Error>; }
    impl<T, U: TryFrom<T>> TryInto<U> for T { type Error = U::Error; #[inline] fn try_into(self) -> Result<U, U::Error> { U::try_from(self) } }
    impl<T, U: Into<T>> TryFrom<U> for T { type Error = Infallible; #[inline] fn try_from(value: U) -> Result<T, Infallible> { Ok(U::into(value)) } }
    pub type Infallible = !;
    #[inline] pub const fn identity<T>(x: T) -> T { x }
    macro_rules! widen { ($($a:ty => $($b:ty)*;)*) => { $($( impl From<$a> for $b { #[inline] fn from(x: $a) -> $b { x as $b } } )*)* } }
    widen! { bool => u8 u16 u32 u64 u128 usize i8 i16 i32 i64 i128 isize; u8 => u16 u32 u64 u128 usize i16 i32 i64 i128 isize f32 f64; u16 => u32 u64 u128 usize i32 i64 i128 f32 f64; u32 => u64 u128 i64 i128 f64; u64 => u128 i128; i8 => i16 i32 i64 i128 isize f32 f64; i16 => i32 i64 i128 isize f32 f64; i32 => i64 i128 f64; i64 => i128; f32 => f64; }
    macro_rules! bools { ($($t:ty)*) => { $( impl From<bool> for $t { #[inline] fn from(x: bool) -> $t { x as u8 as $t } } )* } }
    bools! { f32 f64 }
}
pub mod default {
    #[lang = "Default"] pub const trait Default: Sized { fn default() -> Self; }
    macro_rules! zero { ($($t:ty)*) => { $( impl Default for $t { #[inline] fn default() -> $t { 0 } } )* } }
    impl Default for f32 { #[inline] fn default() -> f32 { 0.0 } } impl Default for f64 { #[inline] fn default() -> f64 { 0.0 } }
    zero! { i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize }
    impl Default for bool { #[inline] fn default() -> bool { false } }
    impl Default for char { #[inline] fn default() -> char { '\0' } }
    impl Default for () { #[inline] fn default() {} }
}
pub mod hash {
    use super::{mem, slice};
    pub trait Hasher {
        fn finish(&self) -> u64;
        fn write(&mut self, bytes: &[u8]);
        #[inline] fn write_u8(&mut self, i: u8) { self.write(&[i]) }
        #[inline] fn write_u16(&mut self, i: u16) { self.write(unsafe { &mem::transmute::<u16, [u8; 2]>(i) }) }
        #[inline] fn write_u32(&mut self, i: u32) { self.write(unsafe { &mem::transmute::<u32, [u8; 4]>(i) }) }
        #[inline] fn write_u64(&mut self, i: u64) { self.write(unsafe { &mem::transmute::<u64, [u8; 8]>(i) }) }
        #[inline] fn write_u128(&mut self, i: u128) { self.write(unsafe { &mem::transmute::<u128, [u8; 16]>(i) }) }
        #[inline] fn write_usize(&mut self, i: usize) { self.write(unsafe { &mem::transmute::<usize, [u8; mem::size_of::<usize>()]>(i) }) }
        #[inline] fn write_i8(&mut self, i: i8) { self.write_u8(i as u8) }
        #[inline] fn write_i16(&mut self, i: i16) { self.write_u16(i as u16) }
        #[inline] fn write_i32(&mut self, i: i32) { self.write_u32(i as u32) }
        #[inline] fn write_i64(&mut self, i: i64) { self.write_u64(i as u64) }
        #[inline] fn write_i128(&mut self, i: i128) { self.write_u128(i as u128) }
        #[inline] fn write_isize(&mut self, i: isize) { self.write_usize(i as usize) }
        #[inline] fn write_length_prefix(&mut self, len: usize) { self.write_usize(len) }
        #[inline] fn write_str(&mut self, s: &str) { self.write(s.as_bytes()); self.write_u8(0xff) }
    }
    macro_rules! pass { ($($f:ident $t:ty;)*) => { impl<H: Hasher> Hasher for &mut H {
        #[inline] fn finish(&self) -> u64 { (**self).finish() }
        $( #[inline] fn $f(&mut self, x: $t) { (**self).$f(x) } )* } } }
    pass! { write &[u8]; write_u8 u8; write_u16 u16; write_u32 u32; write_u64 u64; write_u128 u128; write_usize usize; write_i8 i8; write_i16 i16; write_i32 i32; write_i64 i64; write_i128 i128; write_isize isize; write_length_prefix usize; write_str &str; }
    pub trait BuildHasher { type Hasher: Hasher; fn build_hasher(&self) -> Self::Hasher;
        fn hash_one<T: Hash>(&self, x: T) -> u64 where Self: Sized, Self::Hasher: Hasher { let mut h = self.build_hasher(); x.hash(&mut h); h.finish() } }
    pub struct BuildHasherDefault<H>(super::marker::PhantomData<fn() -> H>);
    impl<H> BuildHasherDefault<H> { pub const fn new() -> Self { BuildHasherDefault(super::marker::PhantomData) } }
    impl<H: Default + Hasher> BuildHasher for BuildHasherDefault<H> { type Hasher = H; fn build_hasher(&self) -> H { H::default() } }
    impl<H> Clone for BuildHasherDefault<H> { fn clone(&self) -> Self { Self::new() } }
    impl<H> Default for BuildHasherDefault<H> { fn default() -> Self { Self::new() } }
    #[lang = "Hash"] pub trait Hash { fn hash<H: Hasher>(&self, state: &mut H);
        fn hash_slice<H: Hasher>(data: &[Self], state: &mut H) where Self: Sized { for piece in data { piece.hash(state) } } }
    macro_rules! ints { ($($t:ty, $f:ident;)*) => { $( impl Hash for $t { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.$f(*self) }
        #[inline] fn hash_slice<H: Hasher>(data: &[$t], state: &mut H) { state.write(unsafe { slice::from_raw_parts(data.as_ptr() as *const u8, mem::size_of_val(data)) }) } } )* } }
    ints! { u8, write_u8; u16, write_u16; u32, write_u32; u64, write_u64; usize, write_usize; i8, write_i8; i16, write_i16; i32, write_i32; i64, write_i64; isize, write_isize; u128, write_u128; i128, write_i128; }
    impl<F: super::ops::FnPtr> Hash for F { fn hash<H: Hasher>(&self, state: &mut H) { state.write_usize(self.addr()) } }
    impl Hash for bool { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_u8(*self as u8) } }
    impl Hash for char { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_u32(*self as u32) } }
    impl Hash for str { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_str(self) } }
    impl Hash for ! { #[inline] fn hash<H: Hasher>(&self, _: &mut H) { *self } }
    impl crate::cmp::PartialEq for ! { fn eq(&self, _: &!) -> bool { *self } }
    impl crate::cmp::Eq for ! {}
    impl crate::cmp::PartialOrd for ! { fn partial_cmp(&self, _: &!) -> Option<crate::cmp::Ordering> { *self } }
    impl crate::cmp::Ord for ! { fn cmp(&self, _: &!) -> crate::cmp::Ordering { *self } }
    impl Hash for () { #[inline] fn hash<H: Hasher>(&self, _: &mut H) {} }
    impl<T: ?Sized + Hash> Hash for &T { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { (**self).hash(state) } }
    impl<T: ?Sized + Hash> Hash for &mut T { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { (**self).hash(state) } }
    impl<T: Hash> Hash for [T] { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_length_prefix(self.len()); Hash::hash_slice(self, state) } }
}
/// What rustc compiles to instructions, under its names. The bodies are for backends that do not know them.
pub mod intrinsics {
    pub use super::{mem::transmute, process::abort as abort_immediate, ptr::{copy, copy_nonoverlapping, write_bytes}};
    /// The code of `asm!`, and the block with what goes in and what comes out.
    #[rustc_intrinsic] pub unsafe fn asm_(block: *mut u8, code: *const u8);
    /// What is at `p` may be read and changed here, by nobody knows whom.
    #[rustc_intrinsic] pub const fn hide(p: *mut u8);
    /// Integers. Up to 64 bits the calls in here are instructions.
    pub trait Bits: Copy { fn ctpop(self) -> u32; fn ctlz(self) -> u32; fn cttz(self) -> u32; fn bswap(self) -> Self; fn bitreverse(self) -> Self; fn rol(self, n: u32) -> Self; fn ror(self, n: u32) -> Self;
        fn add_with_overflow(self, y: Self) -> (Self, bool); fn sub_with_overflow(self, y: Self) -> (Self, bool); fn mul_with_overflow(self, y: Self) -> (Self, bool);
        fn wadd(self, y: Self) -> Self; fn wsub(self, y: Self) -> Self; fn wmul(self, y: Self) -> Self; fn sadd(self, y: Self) -> Self; fn ssub(self, y: Self) -> Self; fn div(self, y: Self) -> Self; fn rem(self, y: Self) -> Self;
        fn or(self, y: Self) -> Self; fn shl(self, n: u32) -> Self; fn shr(self, n: u32) -> Self; fn u32(self) -> u32; fn three_way(self, y: Self) -> super::cmp::Ordering; }
    macro_rules! plain { ($t:ident) => {
        #[inline] fn wadd(self, y: $t) -> $t { self.wrapping_add(y) } #[inline] fn wsub(self, y: $t) -> $t { self.wrapping_sub(y) } #[inline] fn wmul(self, y: $t) -> $t { self.wrapping_mul(y) } #[inline] fn sadd(self, y: $t) -> $t { self.saturating_add(y) } #[inline] fn ssub(self, y: $t) -> $t { self.saturating_sub(y) }
        #[inline] fn div(self, y: $t) -> $t { self / y } #[inline] fn rem(self, y: $t) -> $t { self % y } #[inline] fn or(self, y: $t) -> $t { self | y } #[inline] fn shl(self, n: u32) -> $t { self << n } #[inline] fn shr(self, n: u32) -> $t { self >> n } #[inline] fn u32(self) -> u32 { self as u32 }
        #[inline] fn three_way(self, y: $t) -> super::cmp::Ordering { if self < y { super::cmp::Ordering::Less } else if self == y { super::cmp::Ordering::Equal } else { super::cmp::Ordering::Greater } }
    } }
    macro_rules! bits { ($($t:ident)*) => { $( impl Bits for $t {
        plain! { $t }
        #[inline] fn ctpop(self) -> u32 { ctpop(self) } #[inline] fn ctlz(self) -> u32 { ctlz(self) } #[inline] fn cttz(self) -> u32 { cttz(self) }
        #[inline] fn bswap(self) -> $t { bswap(self) } #[inline] fn bitreverse(self) -> $t { bitreverse(self) } #[inline] fn rol(self, n: u32) -> $t { rotate_left(self, n) } #[inline] fn ror(self, n: u32) -> $t { rotate_right(self, n) }
        #[inline] fn add_with_overflow(self, y: $t) -> ($t, bool) { add_with_overflow(self, y) } #[inline] fn sub_with_overflow(self, y: $t) -> ($t, bool) { sub_with_overflow(self, y) } #[inline] fn mul_with_overflow(self, y: $t) -> ($t, bool) { mul_with_overflow(self, y) }
    } )* } }
    bits! { i8 i16 i32 i64 isize u8 u16 u32 u64 usize }
    macro_rules! wide { ($t:ident $($m:tt)*) => { impl Bits for $t {
        plain! { $t }
        fn ctpop(self) -> u32 { ctpop(self as u64) + ctpop((self as u128 >> 64) as u64) }
        fn ctlz(self) -> u32 { let h = (self as u128 >> 64) as u64; if h != 0 { ctlz(h) } else { 64 + ctlz(self as u64) } }
        fn cttz(self) -> u32 { let l = self as u64; if l != 0 { cttz(l) } else { 64 + cttz((self as u128 >> 64) as u64) } }
        fn bswap(self) -> $t { ((bswap(self as u64) as u128) << 64 | bswap((self as u128 >> 64) as u64) as u128) as $t }
        fn bitreverse(self) -> $t { ((bitreverse(self as u64) as u128) << 64 | bitreverse((self as u128 >> 64) as u64) as u128) as $t }
        fn rol(self, n: u32) -> $t { let n = n & 127; if n == 0 { self } else { let x = self as u128; (x << n | x >> 128 - n) as $t } }
        fn ror(self, n: u32) -> $t { self.rol(0u32.wrapping_sub(n)) }
        $($m)*
    } } }
    wide! { u128
        fn add_with_overflow(self, y: u128) -> (u128, bool) { let r = self.wrapping_add(y); (r, r < self) }
        fn sub_with_overflow(self, y: u128) -> (u128, bool) { (self.wrapping_sub(y), self < y) }
        fn mul_with_overflow(self, y: u128) -> (u128, bool) { let r = self.wrapping_mul(y); (r, (self | y) >> 64 != 0 && self != 0 && r / self != y) } }
    wide! { i128
        fn add_with_overflow(self, y: i128) -> (i128, bool) { let r = self.wrapping_add(y); (r, (self ^ r) & (y ^ r) < 0) }
        fn sub_with_overflow(self, y: i128) -> (i128, bool) { let r = self.wrapping_sub(y); (r, (self ^ y) & (self ^ r) < 0) }
        fn mul_with_overflow(self, y: i128) -> (i128, bool) { let r = self.wrapping_mul(y); (r, if self == -1 { y == i128::MIN } else { self != 0 && r / self != y }) } }
    pub trait Float: Copy { fn sqrt(self) -> Self; fn fabs(self) -> Self; fn floor(self) -> Self; fn ceil(self) -> Self; fn trunc(self) -> Self; fn rint(self) -> Self; fn round(self) -> Self; fn fma(self, b: Self, c: Self) -> Self; fn muladd(self, b: Self, c: Self) -> Self; fn copysign(self, y: Self) -> Self; fn min_number(self, y: Self) -> Self; fn max_number(self, y: Self) -> Self; }
    macro_rules! floats { ($($t:ident $f:ident)*) => { $( impl Float for $t {
        #[inline] fn sqrt(self) -> $t { sqrt(self) } #[inline] fn fabs(self) -> $t { fabs(self) } #[inline] fn floor(self) -> $t { floor(self) } #[inline] fn ceil(self) -> $t { ceil(self) } #[inline] fn trunc(self) -> $t { trunc(self) }
        #[inline] fn rint(self) -> $t { round_ties_even(self) } #[inline] fn round(self) -> $t { round(self) } fn fma(self, b: $t, c: $t) -> $t { $f(self, b, c) }
        #[inline] fn muladd(self, b: $t, c: $t) -> $t { self * b + c } #[inline] fn copysign(self, y: $t) -> $t { self.copysign(y) }
        #[inline] fn min_number(self, y: $t) -> $t { if self < y || y != y { self } else { y } } #[inline] fn max_number(self, y: $t) -> $t { if self > y || y != y { self } else { y } }
    } )* } }
    floats! { f32 fmaf f64 fma64 }
    #[rustc_intrinsic] #[inline] pub const fn ctpop<T: Bits>(x: T) -> u32 { x.ctpop() }
    #[rustc_intrinsic] #[inline] pub const fn ctlz<T: Bits>(x: T) -> u32 { x.ctlz() }
    #[rustc_intrinsic] #[inline] pub const fn cttz<T: Bits>(x: T) -> u32 { x.cttz() }
    #[inline] pub const unsafe fn ctlz_nonzero<T: Bits>(x: T) -> u32 { x.ctlz() }
    #[inline] pub const unsafe fn cttz_nonzero<T: Bits>(x: T) -> u32 { x.cttz() }
    #[rustc_intrinsic] #[inline] pub const fn bswap<T: Bits>(x: T) -> T { x.bswap() }
    #[rustc_intrinsic] #[inline] pub const fn bitreverse<T: Bits>(x: T) -> T { x.bitreverse() }
    #[rustc_intrinsic] #[inline] pub const fn rotate_left<T: Bits>(x: T, shift: u32) -> T { x.rol(shift) }
    #[rustc_intrinsic] #[inline] pub const fn rotate_right<T: Bits>(x: T, shift: u32) -> T { x.ror(shift) }
    #[rustc_intrinsic] #[inline] pub const fn add_with_overflow<T: Bits>(x: T, y: T) -> (T, bool) { x.add_with_overflow(y) }
    #[rustc_intrinsic] #[inline] pub const fn sub_with_overflow<T: Bits>(x: T, y: T) -> (T, bool) { x.sub_with_overflow(y) }
    #[rustc_intrinsic] #[inline] pub const fn mul_with_overflow<T: Bits>(x: T, y: T) -> (T, bool) { x.mul_with_overflow(y) }
    #[inline] pub const fn wrapping_add<T: Bits>(x: T, y: T) -> T { x.wadd(y) }
    #[inline] pub const fn wrapping_sub<T: Bits>(x: T, y: T) -> T { x.wsub(y) }
    #[inline] pub const fn wrapping_mul<T: Bits>(x: T, y: T) -> T { x.wmul(y) }
    #[inline] pub const fn saturating_add<T: Bits>(x: T, y: T) -> T { x.sadd(y) }
    #[inline] pub const fn saturating_sub<T: Bits>(x: T, y: T) -> T { x.ssub(y) }
    #[inline] pub const fn is_val_statically_known<T: Copy>(_arg: T) -> bool { false }
    #[inline] pub const unsafe fn unchecked_add<T: Bits>(x: T, y: T) -> T { x.wadd(y) }
    #[inline] pub const unsafe fn unchecked_sub<T: Bits>(x: T, y: T) -> T { x.wsub(y) }
    #[inline] pub const unsafe fn unchecked_mul<T: Bits>(x: T, y: T) -> T { x.wmul(y) }
    #[inline] pub const unsafe fn unchecked_div<T: Bits>(x: T, y: T) -> T { x.div(y) }
    #[inline] pub const unsafe fn unchecked_rem<T: Bits>(x: T, y: T) -> T { x.rem(y) }
    #[inline] pub const unsafe fn transmute_unchecked<Src, Dst>(src: Src) -> Dst { super::mem::transmute_copy(&super::mem::MaybeUninit::new(src)) }
    /// Only where the library itself is wrong.
    #[inline] pub const unsafe fn unreachable() -> ! { super::hint::unreachable_unchecked() }
    /// Is the program checked for overflow? A body with this in it is one for each answer.
    #[rustc_intrinsic] pub const fn overflow_checks() -> bool;
    /// Is it to look for broken promises of `unsafe` code?
    #[rustc_intrinsic] pub const fn ub_checks() -> bool;
    use crate::intrinsics_::{CarryingMulAdd, FunnelShift};
    #[inline] pub const fn carrying_mul_add<T: CarryingMulAdd<Unsigned = U>, U>(a: T, b: T, c: T, carry: T) -> (U, T) { a.carrying_mul_add(b, c, carry) }
    #[inline] pub const unsafe fn unchecked_funnel_shl<T: FunnelShift>(a: T, b: T, shift: u32) -> T { a.unchecked_funnel_shl(b, shift) }
    #[inline] pub const unsafe fn unchecked_funnel_shr<T: FunnelShift>(a: T, b: T, shift: u32) -> T { a.unchecked_funnel_shr(b, shift) }
    #[inline] pub const unsafe fn exact_div<T: Bits>(x: T, y: T) -> T { x.div(y) }
    #[inline] pub const unsafe fn disjoint_bitor<T: Bits>(x: T, y: T) -> T { x.or(y) }
    #[inline] pub const unsafe fn unchecked_shl<T: Bits, U: Bits>(x: T, y: U) -> T { x.shl(y.u32()) }
    #[inline] pub const unsafe fn unchecked_shr<T: Bits, U: Bits>(x: T, y: U) -> T { x.shr(y.u32()) }
    #[inline] pub const fn three_way_compare<T: Bits>(lhs: T, rhs: T) -> super::cmp::Ordering { lhs.three_way(rhs) }
    #[inline] pub const unsafe fn assume(b: bool) {}
    #[inline] pub const fn cold_path() {}
    #[inline] pub const fn likely(b: bool) -> bool { b }
    #[inline] pub const fn unlikely(b: bool) -> bool { b }
    #[inline] pub const fn select_unpredictable<T>(b: bool, true_val: T, false_val: T) -> T { if b { true_val } else { false_val } }
    #[inline] pub unsafe fn volatile_load<T>(src: *const T) -> T { super::ptr::read_volatile(src) }
    #[inline] pub unsafe fn volatile_store<T>(dst: *mut T, val: T) { super::ptr::write_volatile(dst, val) }
    #[inline] pub const fn fma<T: Float>(a: T, b: T, c: T) -> T { a.fma(b, c) }
    /// May round twice.
    #[inline] pub const fn fmuladd<T: Float>(a: T, b: T, c: T) -> T { a.muladd(b, c) }
    #[inline] pub const fn copysign<T: Float>(x: T, y: T) -> T { x.copysign(y) }
    #[inline] pub const fn minimum_number_nsz<T: Float>(x: T, y: T) -> T { x.min_number(y) }
    #[inline] pub const fn maximum_number_nsz<T: Float>(x: T, y: T) -> T { x.max_number(y) }
    #[rustc_intrinsic] #[inline] pub const fn sqrt<T: Float>(x: T) -> T { x.sqrt() }
    #[rustc_intrinsic] #[inline] pub const fn fabs<T: Float>(x: T) -> T { x.fabs() }
    #[rustc_intrinsic] #[inline] pub const fn floor<T: Float>(x: T) -> T { x.floor() }
    #[rustc_intrinsic] #[inline] pub const fn ceil<T: Float>(x: T) -> T { x.ceil() }
    #[rustc_intrinsic] #[inline] pub const fn trunc<T: Float>(x: T) -> T { x.trunc() }
    #[rustc_intrinsic] #[inline] pub const fn round_ties_even<T: Float>(x: T) -> T { x.rint() }
    #[rustc_intrinsic] #[inline] pub const fn round<T: Float>(x: T) -> T { x.round() }
    /// The product is exact as `f64`; the sum gets an odd last bit if it is not, so that rounding it again is right.
    const fn fmaf(a: f32, b: f32, c: f32) -> f32 {
        let (p, z) = (a as f64 * b as f64, c as f64);
        let s = p + z;
        if !s.is_finite() { return s as f32; }
        let v = s - p; let e = (p - (s - v)) + (z - v);
        let b = s.to_bits();
        if e != 0.0 && b & 1 == 0 { f64::from_bits(if (e > 0.0) == (s > 0.0) { b + 1 } else { b - 1 }) as f32 } else { s as f32 }
    }
    /// The digits of a number that is not 0, as 53 bits, and what the last one counts.
    const fn digits(x: f64) -> (u64, i32) { let b = x.to_bits(); let (m, e) = (b & (1 << 52) - 1, (b >> 52 & 2047) as i32); if e != 0 { (m | 1 << 52, e - 1075) } else { let n = ctlz(m) - 11; (m << n, -1074 - n as i32) } }
    const fn sticky(x: u128, n: i32) -> u128 { if n == 0 { x } else if n > 127 { (x != 0) as u128 } else { x >> n | (x << 128 - n != 0) as u128 } }
    const fn fma64(a: f64, b: f64, c: f64) -> f64 {
        if !a.is_finite() || !b.is_finite() || a == 0.0 || b == 0.0 { return a * b + c; }
        if !c.is_finite() { return c + c; }
        if c == 0.0 { return a * b; }
        let ((ma, ea), (mb, eb), (mc, ec)) = (digits(a), digits(b), digits(c));
        // Both as numbers of the same last digit; what does not fit counts as more than nothing.
        let (mut p, mut e) = ((ma as u128 * mb as u128) << 20, ea + eb - 20);
        let z; let d = ec - e;
        if d > 73 { z = (mc as u128) << 73; p = sticky(p, d - 73); e = ec - 73; } else if d >= 0 { z = (mc as u128) << d; } else { z = sticky(mc as u128, -d); }
        let (np, nz) = ((a < 0.0) != (b < 0.0), c < 0.0);
        let (r, neg) = if np == nz { (p + z, np) } else if p > z { (p - z, np) } else if p < z { (z - p, nz) } else { return 0.0; };
        let mut n = 128 - ctlz(r) as i32 - 53;
        if e + n < -1074 { n = -1074 - e; }
        let mut m = if n <= 0 { (r << -n) as u64 } else { let q = sticky(r, n - 1); if n == 1 { (q >> 1) as u64 + (q & 1) as u64 * (q >> 1 & 1) as u64 } else { let q = sticky(r, n - 2); (q >> 2) as u64 + (q & 3 == 3 || q & 7 == 6) as u64 } };
        let x = e + n + 1074;
        m = if x >= 2046 { 2047 << 52 } else { m + ((x as u64) << 52) };
        f64::from_bits(if neg { m | 1 << 63 } else { m })
    }
    /// Those that need a libm.
    pub trait Libm: Copy { fn sin(self) -> Self; fn cos(self) -> Self; fn exp(self) -> Self; fn exp2(self) -> Self; fn log(self) -> Self; fn log2(self) -> Self; fn log10(self) -> Self; fn powf(self, y: Self) -> Self; }
    macro_rules! libm { ($t:ident $($n:ident $f:ident)*) => { impl Libm for $t { $( #[inline] fn $n(self) -> $t { unsafe { super::cmath::$f(self) } } )* #[inline] fn powf(self, y: $t) -> $t { libm!(@ $t self, y) } } };
        (@ f32 $x:expr, $y:expr) => { unsafe { super::cmath::powf($x, $y) } }; (@ f64 $x:expr, $y:expr) => { unsafe { super::cmath::pow($x, $y) } } }
    libm! { f32 sin sinf cos cosf exp expf exp2 exp2f log logf log2 log2f log10 log10f } libm! { f64 sin sin cos cos exp exp exp2 exp2 log log log2 log2 log10 log10 }
    #[inline] pub fn sin<T: Libm>(x: T) -> T { x.sin() } #[inline] pub fn cos<T: Libm>(x: T) -> T { x.cos() } #[inline] pub fn exp<T: Libm>(x: T) -> T { x.exp() } #[inline] pub fn exp2<T: Libm>(x: T) -> T { x.exp2() } #[inline] pub fn log<T: Libm>(x: T) -> T { x.log() } #[inline] pub fn log2<T: Libm>(x: T) -> T { x.log2() } #[inline] pub fn log10<T: Libm>(x: T) -> T { x.log10() }
    #[inline] pub fn powf<T: Libm>(a: T, x: T) -> T { a.powf(x) }
    /// The orderings of atomic operations.
    #[derive(Debug, ConstParamTy, PartialEq, Eq)] pub enum AtomicOrdering { Relaxed = 0, Release = 1, Acquire = 2, AcqRel = 3, SeqCst = 4 }
    use self::AtomicOrdering as AO;
    /// Integers in memory that others change too. What a machine has no instruction for is tried until nobody interferes; without threads nobody does.
    pub trait Atom: Copy { unsafe fn load(p: *const Self) -> Self; unsafe fn store(p: *mut Self, v: Self); unsafe fn xchg(p: *mut Self, v: Self) -> Self; unsafe fn cxchg(p: *mut Self, old: Self, v: Self) -> (Self, bool); unsafe fn xadd(p: *mut Self, v: Self) -> Self; unsafe fn xsub(p: *mut Self, v: Self) -> Self;
        unsafe fn and(p: *mut Self, v: Self) -> Self; unsafe fn nand(p: *mut Self, v: Self) -> Self; unsafe fn or(p: *mut Self, v: Self) -> Self; unsafe fn xor(p: *mut Self, v: Self) -> Self; unsafe fn max(p: *mut Self, v: Self) -> Self; unsafe fn min(p: *mut Self, v: Self) -> Self; }
    macro_rules! retry { ($p:ident $old:ident $new:expr) => { { let mut $old = Atom::load($p as *const Self); loop { let (x, ok) = Atom::cxchg($p, $old, $new); if ok { return x; } $old = x; } } } }
    macro_rules! atoms { ($($t:ident)*) => { $( impl Atom for $t {
        #[cfg(target_arch = "wasm32")] #[inline] unsafe fn load(p: *const $t) -> $t { *p }
        #[cfg(target_arch = "wasm32")] #[inline] unsafe fn store(p: *mut $t, v: $t) { *p = v }
        #[cfg(target_arch = "wasm32")] #[inline] unsafe fn xchg(p: *mut $t, v: $t) -> $t { let old = *p; *p = v; old }
        #[cfg(target_arch = "wasm32")] #[inline] unsafe fn cxchg(p: *mut $t, old: $t, v: $t) -> ($t, bool) { let x = *p; if x == old { *p = v; } (x, x == old) }
        #[cfg(target_arch = "wasm32")] #[inline] unsafe fn xadd(p: *mut $t, v: $t) -> $t { let old = *p; *p = old.wrapping_add(v); old }
        #[cfg(not(target_arch = "wasm32"))] #[inline] unsafe fn load(p: *const $t) -> $t { atomic_load::<$t, { AO::SeqCst }, false>(p) }
        #[cfg(not(target_arch = "wasm32"))] #[inline] unsafe fn store(p: *mut $t, v: $t) { atomic_store::<$t, { AO::SeqCst }, false>(p, v) }
        #[cfg(not(target_arch = "wasm32"))] #[inline] unsafe fn xchg(p: *mut $t, v: $t) -> $t { atomic_xchg::<$t, { AO::SeqCst }>(p, v) }
        #[cfg(not(target_arch = "wasm32"))] #[inline] unsafe fn cxchg(p: *mut $t, old: $t, v: $t) -> ($t, bool) { atomic_cxchg::<$t, { AO::SeqCst }, { AO::SeqCst }>(p, old, v) }
        #[cfg(not(target_arch = "wasm32"))] #[inline] unsafe fn xadd(p: *mut $t, v: $t) -> $t { atomic_xadd::<$t, $t, { AO::SeqCst }>(p, v) }
        #[cfg(target_arch = "aarch64")] #[inline] unsafe fn and(p: *mut $t, v: $t) -> $t { atomic_and::<$t, $t, { AO::SeqCst }>(p, v) }
        #[cfg(target_arch = "aarch64")] #[inline] unsafe fn or(p: *mut $t, v: $t) -> $t { atomic_or::<$t, $t, { AO::SeqCst }>(p, v) }
        #[cfg(target_arch = "aarch64")] #[inline] unsafe fn xor(p: *mut $t, v: $t) -> $t { atomic_xor::<$t, $t, { AO::SeqCst }>(p, v) }
        #[cfg(target_arch = "aarch64")] #[inline] unsafe fn max(p: *mut $t, v: $t) -> $t { atomic_max::<$t, { AO::SeqCst }>(p, v) }
        #[cfg(target_arch = "aarch64")] #[inline] unsafe fn min(p: *mut $t, v: $t) -> $t { atomic_min::<$t, { AO::SeqCst }>(p, v) }
        #[cfg(not(target_arch = "aarch64"))] unsafe fn and(p: *mut $t, v: $t) -> $t { retry!(p old old & v) }
        #[cfg(not(target_arch = "aarch64"))] unsafe fn or(p: *mut $t, v: $t) -> $t { retry!(p old old | v) }
        #[cfg(not(target_arch = "aarch64"))] unsafe fn xor(p: *mut $t, v: $t) -> $t { retry!(p old old ^ v) }
        #[cfg(not(target_arch = "aarch64"))] unsafe fn max(p: *mut $t, v: $t) -> $t { retry!(p old if old > v { old } else { v }) }
        #[cfg(not(target_arch = "aarch64"))] unsafe fn min(p: *mut $t, v: $t) -> $t { retry!(p old if old < v { old } else { v }) }
        #[inline] unsafe fn xsub(p: *mut $t, v: $t) -> $t { Self::xadd(p, v.wrapping_neg()) }
        unsafe fn nand(p: *mut $t, v: $t) -> $t { retry!(p old !(old & v)) }
    } )* } }
    atoms! { i8 i16 i32 i64 isize u8 u16 u32 u64 usize }
    // The value of a type of 1, 2, 4 or 8 bytes as an integer; only the greater and the smaller of two ask for its sign.
    macro_rules! sized { ($t:ident $r:ident $a:ident $b:ident $c:ident $d:ident $($call:tt)*) => { match super::mem::size_of::<$t>() { 1 => sized!(@ $r $a $($call)*), 2 => sized!(@ $r $b $($call)*), 4 => sized!(@ $r $c $($call)*), 8 => sized!(@ $r $d $($call)*), _ => panic!("no atomic operation for a type of this size") } };
        (@ value $i:ident $f:ident $p:ident $($v:ident)*) => { super::mem::transmute_copy(&<$i as Atom>::$f($p as *mut $i, $(super::mem::transmute_copy(&$v)),*)) };
        (@ pair $i:ident $f:ident $p:ident $($v:ident)*) => { { let (x, ok) = <$i as Atom>::$f($p as *mut $i, $(super::mem::transmute_copy(&$v)),*); (super::mem::transmute_copy(&x), ok) } } }
    #[rustc_intrinsic] pub unsafe fn atomic_load<T: Copy, const ORD: AtomicOrdering, const VOLATILE: bool>(src: *const T) -> T { sized!(T value u8 u16 u32 u64 load src) }
    #[rustc_intrinsic] pub unsafe fn atomic_store<T: Copy, const ORD: AtomicOrdering, const VOLATILE: bool>(dst: *mut T, val: T) { sized!(T value u8 u16 u32 u64 store dst val) }
    #[rustc_intrinsic] pub unsafe fn atomic_xchg<T: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: T) -> T { sized!(T value u8 u16 u32 u64 xchg dst src) }
    #[rustc_intrinsic] pub unsafe fn atomic_cxchg<T: Copy, const ORD_SUCC: AtomicOrdering, const ORD_FAIL: AtomicOrdering>(dst: *mut T, old: T, src: T) -> (T, bool) { sized!(T pair u8 u16 u32 u64 cxchg dst old src) }
    #[rustc_intrinsic] pub unsafe fn atomic_cxchgweak<T: Copy, const ORD_SUCC: AtomicOrdering, const ORD_FAIL: AtomicOrdering>(dst: *mut T, old: T, src: T) -> (T, bool) { sized!(T pair u8 u16 u32 u64 cxchg dst old src) }
    #[rustc_intrinsic] pub unsafe fn atomic_xadd<T: Copy, U: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: U) -> T { sized!(T value u8 u16 u32 u64 xadd dst src) }
    pub unsafe fn atomic_xsub<T: Copy, U: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: U) -> T { sized!(T value u8 u16 u32 u64 xsub dst src) }
    #[rustc_intrinsic] pub unsafe fn atomic_and<T: Copy, U: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: U) -> T { sized!(T value u8 u16 u32 u64 and dst src) }
    pub unsafe fn atomic_nand<T: Copy, U: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: U) -> T { sized!(T value u8 u16 u32 u64 nand dst src) }
    #[rustc_intrinsic] pub unsafe fn atomic_or<T: Copy, U: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: U) -> T { sized!(T value u8 u16 u32 u64 or dst src) }
    #[rustc_intrinsic] pub unsafe fn atomic_xor<T: Copy, U: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: U) -> T { sized!(T value u8 u16 u32 u64 xor dst src) }
    #[rustc_intrinsic] pub unsafe fn atomic_max<T: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: T) -> T { sized!(T value i8 i16 i32 i64 max dst src) }
    #[rustc_intrinsic] pub unsafe fn atomic_min<T: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: T) -> T { sized!(T value i8 i16 i32 i64 min dst src) }
    #[rustc_intrinsic] pub unsafe fn atomic_umax<T: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: T) -> T { sized!(T value u8 u16 u32 u64 max dst src) }
    #[rustc_intrinsic] pub unsafe fn atomic_umin<T: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: T) -> T { sized!(T value u8 u16 u32 u64 min dst src) }
    #[rustc_intrinsic] pub unsafe fn atomic_fence<const ORD: AtomicOrdering>() { atomic_fence::<ORD>() }
    #[rustc_intrinsic] pub unsafe fn atomic_singlethreadfence<const ORD: AtomicOrdering>() { atomic_singlethreadfence::<ORD>() }
    #[rustc_intrinsic] pub const fn size_of<T>() -> usize { size_of::<T>() }
    #[rustc_intrinsic] pub const fn align_of<T>() -> usize { align_of::<T>() }
    #[rustc_intrinsic] pub const fn type_name<T: ?Sized>() -> &'static str;
    /// 0 of what is no enum. With 64 bits, whatever `repr` says.
    #[rustc_intrinsic] pub const fn discriminant_value<T>(v: &T) -> i64;
    #[rustc_intrinsic] pub const fn needs_drop<T>() -> bool { needs_drop::<T>() }
    // The rest is not of rustc's: an error unless both types have the same size; a value that is not there yet.
    #[rustc_intrinsic] pub const fn same_size<A, B>() { same_size::<A, B>() }
    #[rustc_intrinsic] pub const fn uninit<T>() -> T { uninit::<T>() }
    #[rustc_intrinsic] pub unsafe fn drop_in_place<T: ?Sized>(p: *mut T) { drop_in_place(p) }
}
pub mod marker {
    /// In rustc a derive macro; the trait it is for is `ConstParamTy_`. What it asks of a type is not checked.
    pub trait ConstParamTy {}
    pub trait ConstParamTy_: StructuralPartialEq + Eq {}
    /// Of types with a `PartialEq` by hand whose constants may be patterns all the same: they are compared by their fields.
    #[lang = "structural_peq"] pub(crate) trait StructuralPartialEq {}
    macro_rules! by_fields { ($($t:ty)*) => { $(impl StructuralPartialEq for $t {})* } }
    by_fields! { u8 u16 u32 u64 usize i8 i16 i32 i64 isize }
    #[lang = "sized"] pub trait Sized {}
    #[lang = "copy"] pub trait Copy: Clone {}
    #[lang = "unsize"] pub trait Unsize<T: ?Sized> {}
    #[lang = "tuple_trait"] pub trait Tuple {}
    #[lang = "destruct"] pub const trait Destruct {}
    #[lang = "send"] pub unsafe auto trait Send {}
    impl<T: ?Sized> !Send for *const T {} impl<T: ?Sized> !Send for *mut T {}
    unsafe impl<T: Sync + ?Sized> Send for &T {}
    #[lang = "sync"] pub unsafe auto trait Sync {}
    impl<T: ?Sized> !Sync for *const T {} impl<T: ?Sized> !Sync for *mut T {}
    /// Not lent out mutably: there is no `UnsafeCell` in it, except behind a pointer.
    pub unsafe auto trait Freeze {} impl<T: ?Sized> !Freeze for super::cell::UnsafeCell<T> {} unsafe impl<T: ?Sized> Freeze for PhantomData<T> {}
    unsafe impl<T: ?Sized> Freeze for *const T {} unsafe impl<T: ?Sized> Freeze for *mut T {} unsafe impl<T: ?Sized> Freeze for &T {} unsafe impl<T: ?Sized> Freeze for &mut T {}
    #[lang = "unpin"] pub auto trait Unpin {}
    #[derive(Debug, Default, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)] pub struct PhantomPinned;
    impl !Unpin for PhantomPinned {}
    impl<T: ?Sized> Unpin for &T {} impl<T: ?Sized> Unpin for &mut T {} impl<T: ?Sized> Unpin for *const T {} impl<T: ?Sized> Unpin for *mut T {}
    #[lang = "phantom_data"] pub struct PhantomData<T: ?Sized>;
    impl<T: ?Sized> Clone for PhantomData<T> { #[inline] fn clone(&self) -> Self { PhantomData } }
    impl<T: ?Sized> Copy for PhantomData<T> {}
    impl<T: ?Sized> PartialEq for PhantomData<T> { #[inline] fn eq(&self, _: &PhantomData<T>) -> bool { true } }
    impl<T: ?Sized> Eq for PhantomData<T> {} impl<T: ?Sized> StructuralPartialEq for PhantomData<T> {}
    impl<T: ?Sized> PartialOrd for PhantomData<T> { #[inline] fn partial_cmp(&self, _: &PhantomData<T>) -> Option<super::cmp::Ordering> { Some(super::cmp::Ordering::Equal) } }
    impl<T: ?Sized> Ord for PhantomData<T> { #[inline] fn cmp(&self, _: &PhantomData<T>) -> super::cmp::Ordering { super::cmp::Ordering::Equal } }
    impl<T: ?Sized> super::hash::Hash for PhantomData<T> { #[inline] fn hash<H: super::hash::Hasher>(&self, _: &mut H) {} }
    impl<T: ?Sized> Default for PhantomData<T> { #[inline] fn default() -> Self { PhantomData } }
}
pub mod clone { /// Its `clone` copies the bytes: of all that is `Copy`, with us.
    #[rustc_unsafe_specialization_marker] pub trait TrivialClone: Clone {} impl<T: Copy> TrivialClone for T {}
    /// Clones into memory without a value, also what has no size.
    pub unsafe trait CloneToUninit { unsafe fn clone_to_uninit(&self, dest: *mut u8); }
    unsafe impl<T: Clone> CloneToUninit for T { #[inline] unsafe fn clone_to_uninit(&self, dest: *mut u8) { unsafe { (dest as *mut T).write(self.clone()) } } }
    unsafe impl<T: Clone> CloneToUninit for [T] {
        unsafe fn clone_to_uninit(&self, dest: *mut u8) {
            /// What there is so far, if a `clone` panics.
            struct Part<T> { to: *mut T, n: usize }
            impl<T> Drop for Part<T> { fn drop(&mut self) { unsafe { super::ptr::drop_in_place(super::ptr::slice_from_raw_parts_mut(self.to, self.n)) } } }
            let mut p = Part { to: dest as *mut T, n: 0 };
            while p.n < self.len() { let x = self[p.n].clone(); unsafe { p.to.add(p.n).write(x); } p.n += 1; }
            super::mem::forget(p);
        }
    }
    unsafe impl CloneToUninit for str { unsafe fn clone_to_uninit(&self, dest: *mut u8) { unsafe { self.as_bytes().clone_to_uninit(dest) } } }
    unsafe impl CloneToUninit for super::ffi::CStr { unsafe fn clone_to_uninit(&self, dest: *mut u8) { unsafe { self.to_bytes_with_nul().clone_to_uninit(dest) } } }
    #[lang = "clone"] pub const trait Clone: Sized { fn clone(&self) -> Self; #[inline] fn clone_from(&mut self, source: &Self) { *self = source.clone() } } }
pub mod primitive {
    pub use bool; pub use char; pub use str; pub use f32; pub use f64; pub use i8; pub use i16; pub use i32; pub use i64; pub use i128; pub use isize;
    pub use u8; pub use u16; pub use u32; pub use u64; pub use u128; pub use usize;
}
pub mod hint {
    pub(crate) use super::intrinsics::unlikely;
    #[inline] pub const fn black_box<T>(dummy: T) -> T { let mut d = super::mem::ManuallyDrop::new(dummy); super::intrinsics::hide(&raw mut d as *mut u8); super::mem::ManuallyDrop::into_inner(d) }
    #[inline] pub const unsafe fn unreachable_unchecked() -> ! { panic!("unreachable code was reached") }
    #[inline] pub const unsafe fn assert_unchecked(cond: bool) { if !cond { panic!("unreachable code was reached") } }
    #[inline] pub fn spin_loop() {}
    #[inline] pub const fn cold_path() {}
    #[inline] pub fn select_unpredictable<T>(condition: bool, true_val: T, false_val: T) -> T { if condition { true_val } else { false_val } }
    #[inline] pub const fn must_use<T>(value: T) -> T { value }
}
pub mod mem {
    pub use crate::{drop_guard::DropGuard, mem_::SizedTypeProperties};
    use super::intrinsics;
    pub use super::__offset_of as offset_of;
    #[rustc_intrinsic] pub const fn size_of<T>() -> usize { size_of::<T>() }
    #[rustc_intrinsic] pub const fn align_of<T>() -> usize { align_of::<T>() }
    #[rustc_intrinsic] pub const fn needs_drop<T>() -> bool { needs_drop::<T>() }
    #[inline] pub fn min_align_of<T>() -> usize { align_of::<T>() }
    #[inline] pub fn min_align_of_val<T: ?Sized>(val: &T) -> usize { align_of_val(val) }
    pub struct Discriminant<T>(i64, super::marker::PhantomData<fn() -> T>);
    impl<T> Copy for Discriminant<T> {} impl<T> Clone for Discriminant<T> { #[inline] fn clone(&self) -> Self { *self } }
    impl<T> PartialEq for Discriminant<T> { #[inline] fn eq(&self, o: &Self) -> bool { self.0 == o.0 } } impl<T> Eq for Discriminant<T> {}
    impl<T> super::hash::Hash for Discriminant<T> { fn hash<H: super::hash::Hasher>(&self, state: &mut H) { state.write_isize(self.0 as isize) } }
    impl<T> super::fmt::Debug for Discriminant<T> { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { f.debug_tuple("Discriminant").field(&self.0).finish() } }
    #[inline] pub const fn discriminant<T>(v: &T) -> Discriminant<T> { Discriminant(super::intrinsics::discriminant_value(v), super::marker::PhantomData) }
    // For a type with a size as a fn value; calls look at what the pointer carries.
    #[rustc_intrinsic] pub const fn size_of_val<T: ?Sized>(val: &T) -> usize { size_of::<T>() }
    #[rustc_intrinsic] pub const fn align_of_val<T: ?Sized>(val: &T) -> usize { align_of::<T>() }
    #[inline] pub const unsafe fn size_of_val_raw<T: ?Sized>(val: *const T) -> usize { size_of_val(&*val) }
    #[inline] pub const unsafe fn align_of_val_raw<T: ?Sized>(val: *const T) -> usize { align_of_val(&*val) }
    pub use crate::alignment::Alignment;
    #[inline] pub const fn replace<T>(dest: &mut T, src: T) -> T { unsafe { let p = dest as *mut T; let r = p.read(); p.write(src); r } }
    #[inline] pub const fn swap<T>(a: &mut T, b: &mut T) { unsafe { let (p, q) = (a as *mut T, b as *mut T); let x = p.read(); p.write(q.read()); q.write(x); } }
    /// Its value is not dropped with it.
    #[lang = "manually_drop"] #[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)] #[repr(transparent)] pub struct ManuallyDrop<T: ?Sized> { value: T }
    impl<T> ManuallyDrop<T> { #[inline] pub const fn new(value: T) -> ManuallyDrop<T> { ManuallyDrop { value } } #[inline] pub const fn into_inner(slot: ManuallyDrop<T>) -> T { slot.value }
        #[inline] pub unsafe fn take(slot: &mut ManuallyDrop<T>) -> T { (&slot.value as *const T).read() }
    }
    impl<T: ?Sized> ManuallyDrop<T> { #[inline] pub unsafe fn drop(slot: &mut ManuallyDrop<T>) { super::ptr::drop_in_place(&mut slot.value) } }
    impl<T: ?Sized> super::ops::Deref for ManuallyDrop<T> { type Target = T; #[inline] fn deref(&self) -> &T { &self.value } }
    impl<T: ?Sized> super::ops::DerefMut for ManuallyDrop<T> { #[inline] fn deref_mut(&mut self) -> &mut T { &mut self.value } }
    #[inline] pub fn take<T: Default>(dest: &mut T) -> T { replace(dest, T::default()) }
    #[inline] pub fn drop<T>(_x: T) {}
    #[inline] pub const fn forget<T>(t: T) { let _x = MaybeUninit::new(t); }
    #[rustc_intrinsic] #[inline] pub const unsafe fn transmute<Src, Dst>(src: Src) -> Dst { intrinsics::same_size::<Src, Dst>(); transmute_copy(&MaybeUninit::new(src)) }
    #[inline] pub const unsafe fn transmute_copy<Src, Dst>(src: &Src) -> Dst { (src as *const Src as *const Dst).read() }
    #[inline] pub const unsafe fn zeroed<T>() -> T { MaybeUninit::zeroed().assume_init() }
    // A union in the real one: what is in it is never dropped, and need not be there.
    #[lang = "maybe_uninit"] #[repr(transparent)] pub struct MaybeUninit<T> { value: T }
    impl<T: Copy> Copy for MaybeUninit<T> {}
    impl<T: Copy> Clone for MaybeUninit<T> { #[inline] fn clone(&self) -> Self { *self } }
    impl<T> super::fmt::Debug for MaybeUninit<T> { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { let n = super::any::type_name::<Self>(); f.pad(&n[n.find("MaybeUninit").unwrap()..]) } }
    impl<T> MaybeUninit<T> {
        #[inline] pub const fn new(val: T) -> MaybeUninit<T> { MaybeUninit { value: val } }
        #[inline] pub const fn uninit() -> MaybeUninit<T> { intrinsics::uninit() }
        #[inline] pub const fn zeroed() -> MaybeUninit<T> { let mut u: MaybeUninit<T> = MaybeUninit::uninit(); unsafe { super::ptr::write_bytes(&mut u as *mut MaybeUninit<T>, 0, 1); } u }
        #[inline] pub const fn write(&mut self, val: T) -> &mut T { unsafe { let p = self.as_mut_ptr(); p.write(val); &mut *p } }
        #[inline] pub const fn as_ptr(&self) -> *const T { self as *const MaybeUninit<T> as *const T }
        #[inline] pub const fn as_mut_ptr(&mut self) -> *mut T { self as *mut MaybeUninit<T> as *mut T }
        #[inline] pub const unsafe fn assume_init(self) -> T { self.as_ptr().read() }
        #[inline] pub const unsafe fn assume_init_read(&self) -> T { self.as_ptr().read() }
        #[inline] pub unsafe fn assume_init_drop(&mut self) { super::ptr::drop_in_place(self.as_mut_ptr()) }
        #[inline] pub const unsafe fn assume_init_ref(&self) -> &T { &*self.as_ptr() }
        #[inline] pub const unsafe fn assume_init_mut(&mut self) -> &mut T { &mut *self.as_mut_ptr() }
    }
    impl<T> [MaybeUninit<T>] {
        #[inline] pub const unsafe fn assume_init_ref(&self) -> &[T] { &*(self as *const [MaybeUninit<T>] as *const [T]) }
        #[inline] pub const unsafe fn assume_init_mut(&mut self) -> &mut [T] { &mut *(self as *mut [MaybeUninit<T>] as *mut [T]) }
        pub const fn write_copy_of_slice(&mut self, src: &[T]) -> &mut [T] where T: Copy { unsafe { self.copy_from_slice(&*(src as *const [T] as *const [MaybeUninit<T>])); self.assume_init_mut() } }
    }
}
#[macro_export] macro_rules! __asm { ($($t:tt)*) => { builtin # asm($($t)*) } }
#[macro_export] macro_rules! __naked_asm { ($($t:tt)*) => { builtin # naked_asm($($t)*) } }
#[macro_export] macro_rules! __global_asm { ($($t:tt)*) => { const _: () = { fn global_asm_() { builtin # global_asm($($t)*) } }; } }
#[macro_export] macro_rules! __offset_of { ($Container:ty, $($fields:tt)+) => { builtin # offset_of($Container, $($fields)+) } }
#[macro_export] macro_rules! __addr_of { ($place:expr) => { &raw const $place } }
#[macro_export] macro_rules! __addr_of_mut { ($place:expr) => { &raw mut $place } }
pub mod arch { pub use super::{__asm as asm, __naked_asm as naked_asm, __global_asm as global_asm}; }
pub mod ptr {
    use super::{cmp::Ordering, intrinsics, ops::FnPtr};
    impl<F: FnPtr> super::fmt::Debug for F { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { super::fmt::pointer_fmt_inner(self.addr(), f) } }
    impl<F: FnPtr> super::fmt::Pointer for F { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { super::fmt::pointer_fmt_inner(self.addr(), f) } }
    #[inline] pub fn fn_addr_eq<T: FnPtr, U: FnPtr>(f: T, g: U) -> bool { f.addr() == g.addr() }
    #[inline] pub const fn null<T>() -> *const T { 0 as *const T }
    #[inline] pub const fn null_mut<T>() -> *mut T { 0 as *mut T }
    #[inline] pub const fn dangling<T>() -> *const T { super::mem::align_of::<T>() as *const T }
    #[inline] pub const fn dangling_mut<T>() -> *mut T { super::mem::align_of::<T>() as *mut T }
    #[inline] pub const fn without_provenance<T>(addr: usize) -> *const T { addr as *const T }
    #[inline] pub const fn without_provenance_mut<T>(addr: usize) -> *mut T { addr as *mut T }
    #[inline] pub const fn with_exposed_provenance<T>(addr: usize) -> *const T { addr as *const T }
    #[inline] pub const fn with_exposed_provenance_mut<T>(addr: usize) -> *mut T { addr as *mut T }
    #[inline] pub const fn from_ref<T: ?Sized>(r: &T) -> *const T { r }
    #[inline] pub const fn from_mut<T: ?Sized>(r: &mut T) -> *mut T { r }
    #[rustc_intrinsic] pub const fn slice_from_raw_parts<T>(data: *const T, len: usize) -> *const [T] { slice_from_raw_parts(data, len) }
    #[rustc_intrinsic] pub const fn slice_from_raw_parts_mut<T>(data: *mut T, len: usize) -> *mut [T] { slice_from_raw_parts_mut(data, len) }
    pub use super::__addr_of as addr_of; pub use super::__addr_of_mut as addr_of_mut;
    #[inline] pub const unsafe fn read<T>(src: *const T) -> T { src.read() }
    #[inline] pub const unsafe fn read_unaligned<T>(src: *const T) -> T { src.read() }
    #[inline] pub unsafe fn read_volatile<T>(src: *const T) -> T { src.read() }
    #[inline] pub const unsafe fn write<T>(dst: *mut T, src: T) { dst.write(src) }
    #[inline] pub const unsafe fn write_unaligned<T>(dst: *mut T, src: T) { dst.write(src) }
    #[inline] pub unsafe fn write_volatile<T>(dst: *mut T, src: T) { dst.write(src) }
    #[inline] pub const unsafe fn replace<T>(dst: *mut T, src: T) -> T { let r = dst.read(); dst.write(src); r }
    #[inline] pub const unsafe fn swap<T>(a: *mut T, b: *mut T) { let x = a.read(); let y = b.read(); a.write(y); b.write(x); }
    pub const unsafe fn swap_nonoverlapping<T>(a: *mut T, b: *mut T, count: usize) { let mut i = 0; while i < count { swap(a.add(i), b.add(i)); i += 1; } }
    pub const unsafe fn copy_nonoverlapping<T>(src: *const T, dst: *mut T, count: usize) { let mut i = 0; while i < count { dst.add(i).write(src.add(i).read()); i += 1; } }
    pub const unsafe fn copy<T>(src: *const T, dst: *mut T, count: usize) { if dst as *const T <= src { copy_nonoverlapping(src, dst, count) } else { let mut i = count; while i > 0 { i -= 1; dst.add(i).write(src.add(i).read()); } } }
    pub const unsafe fn write_bytes<T>(dst: *mut T, val: u8, count: usize) { let (p, n) = (dst as *mut u8, count * super::mem::size_of::<T>()); let mut i = 0; while i < n { p.add(i).write(val); i += 1; } }
    #[inline] pub unsafe fn drop_in_place<T: ?Sized>(to_drop: *mut T) { intrinsics::drop_in_place(to_drop) }
    #[inline] pub fn eq<T: ?Sized>(a: *const T, b: *const T) -> bool { a == b }
    pub fn hash<T: ?Sized, S: super::hash::Hasher>(p: *const T, into: &mut S) { super::hash::Hash::hash(&p, into) }
    #[inline] pub fn addr_eq<T: ?Sized, U: ?Sized>(p: *const T, q: *const U) -> bool { p as *const u8 == q as *const u8 }
    macro_rules! pointer { ($P:ty, $k:ident, [$($a:tt)*] $($m:tt)*) => { impl<T: ?Sized> $P {
        #[inline] pub const fn is_null(self) -> bool { self as *const u8 == 0 as *const u8 }
        #[inline] pub const fn cast<U>(self) -> pointer!(@ $k U) { self as pointer!(@ $k U) }
        #[inline] pub fn addr(self) -> usize { self as *const u8 as usize }
        #[inline] pub fn expose_provenance(self) -> usize { self as *const u8 as usize }
        #[inline] pub const unsafe fn as_ref<'a>(self) -> Option<&'a T> { if self.is_null() { None } else { Some(&*self) } }
        $($a)*
        #[inline] pub const fn with_metadata_of<U: ?Sized>(self, meta: *const U) -> pointer!(@ $k U) { let mut m = meta as pointer!(@ $k U); unsafe { *(&mut m as *mut pointer!(@ $k U) as *mut *const u8) = self as *const u8; } m }
        #[inline] pub const unsafe fn byte_add(self, count: usize) -> $P { (self as pointer!(@ $k u8)).add(count).with_metadata_of(self) }
        #[inline] pub const unsafe fn byte_sub(self, count: usize) -> $P { (self as pointer!(@ $k u8)).add(count.wrapping_neg()).with_metadata_of(self) }
        #[inline] pub const unsafe fn byte_offset(self, count: isize) -> $P { (self as pointer!(@ $k u8)).add(count as usize).with_metadata_of(self) }
        #[inline] pub const fn wrapping_byte_add(self, count: usize) -> $P { unsafe { self.byte_add(count) } }
        #[inline] pub const fn wrapping_byte_sub(self, count: usize) -> $P { unsafe { self.byte_sub(count) } }
        #[inline] pub const fn wrapping_byte_offset(self, count: isize) -> $P { unsafe { self.byte_offset(count) } }
    } impl<T> $P {
        #[inline] pub const unsafe fn offset(self, count: isize) -> $P { self.add(count as usize) }
        #[inline] pub const unsafe fn sub(self, count: usize) -> $P { self.add(count.wrapping_neg()) }
        #[inline] pub const fn wrapping_offset(self, count: isize) -> $P { unsafe { self.add(count as usize) } }
        #[inline] pub const fn wrapping_add(self, count: usize) -> $P { unsafe { self.add(count) } }
        #[inline] pub const fn wrapping_sub(self, count: usize) -> $P { unsafe { self.add(count.wrapping_neg()) } }
        #[inline] pub const unsafe fn offset_from(self, origin: *const T) -> isize { (self as isize).wrapping_sub(origin as isize) / super::mem::size_of::<T>() as isize }
        #[inline] pub const unsafe fn offset_from_unsigned(self, origin: *const T) -> usize { self.offset_from(origin) as usize }
        #[inline] pub const unsafe fn byte_offset_from<U>(self, origin: *const U) -> isize { (self as isize).wrapping_sub(origin as isize) }
        #[inline] pub const unsafe fn read_unaligned(self) -> T { self.read() }
        #[inline] pub unsafe fn read_volatile(self) -> T { self.read() }
        #[inline] pub const unsafe fn copy_to(self, dest: *mut T, count: usize) { copy(self as *const T, dest, count) }
        #[inline] pub const unsafe fn copy_to_nonoverlapping(self, dest: *mut T, count: usize) { copy_nonoverlapping(self as *const T, dest, count) }
        #[inline] pub fn is_aligned(self) -> bool { self as usize % super::mem::align_of::<T>() == 0 }
        #[inline] pub fn align_offset(self, align: usize) -> usize { let (a, s) = (self as usize, super::mem::size_of::<T>()); let mut n = 0; while n < align { if a.wrapping_add(n.wrapping_mul(s)) % align == 0 { return n; } n += 1; } usize::MAX }
        $($m)*
    } }; (@ c $U:ty) => { *const $U }; (@ m $U:ty) => { *mut $U } }
    pointer! { *const T, c, [#[inline] pub const fn cast_mut(self) -> *mut T { self as *mut T }]
        #[inline] pub(crate) const fn cast_slice(self, len: usize) -> *const [T] { slice_from_raw_parts(self, len) }
        #[inline] pub const fn cast_array<const N: usize>(self) -> *const [T; N] { self as *const [T; N] } }
    impl<T> *const [T] {
        #[inline] pub(crate) unsafe fn get_unchecked<I: super::slice::SliceIndex<[T]>>(self, index: I) -> *const I::Output { index.get_unchecked(self) }
        #[inline] pub const fn len(self) -> usize { unsafe { (*self).len() } }
        #[inline] pub const fn is_empty(self) -> bool { self.len() == 0 }
        #[inline] pub(crate) const fn as_ptr(self) -> *const T { self as *const T }
    }
    impl<T> *mut [T] {
        #[inline] pub const fn len(self) -> usize { unsafe { (*self).len() } }
        #[inline] pub const fn is_empty(self) -> bool { self.len() == 0 }
        #[inline] pub(crate) const fn as_mut_ptr(self) -> *mut T { self as *mut T }
        #[inline] pub(crate) unsafe fn split_at_mut_unchecked(self, mid: usize) -> (*mut [T], *mut [T]) { let p = self as *mut T; (slice_from_raw_parts_mut(p, mid), slice_from_raw_parts_mut(p.add(mid), self.len() - mid)) }
        #[inline] pub(crate) unsafe fn split_at_mut(self, mid: usize) -> (*mut [T], *mut [T]) { assert!(mid <= self.len()); self.split_at_mut_unchecked(mid) }
        #[inline] pub(crate) unsafe fn get_unchecked_mut<I: super::slice::SliceIndex<[T]>>(self, index: I) -> *mut I::Output { index.get_unchecked_mut(self) }
    }
    pointer! { *mut T, m, [
        #[inline] pub const fn cast_const(self) -> *const T { self as *const T }
        #[inline] pub const unsafe fn as_mut<'a>(self) -> Option<&'a mut T> { if self.is_null() { None } else { Some(&mut *self) } }
        #[inline] pub const unsafe fn as_ref_unchecked<'a>(self) -> &'a T { &*self } #[inline] pub const unsafe fn as_mut_unchecked<'a>(self) -> &'a mut T { &mut *self }
        #[inline] pub unsafe fn drop_in_place(self) { drop_in_place(self) }]
        #[inline] pub(crate) const fn cast_slice(self, len: usize) -> *mut [T] { slice_from_raw_parts_mut(self, len) }
        #[inline] pub const fn cast_array<const N: usize>(self) -> *mut [T; N] { self as *mut [T; N] }
        #[inline] pub const unsafe fn write_unaligned(self, val: T) { self.write(val) }
        #[inline] pub unsafe fn write_volatile(self, val: T) { self.write(val) }
        #[inline] pub const unsafe fn write_bytes(self, val: u8, count: usize) { write_bytes(self, val, count) }
        #[inline] pub const unsafe fn copy_from(self, src: *const T, count: usize) { copy(src, self, count) }
        #[inline] pub const unsafe fn copy_from_nonoverlapping(self, src: *const T, count: usize) { copy_nonoverlapping(src, self, count) }
        #[inline] pub const unsafe fn replace(self, src: T) -> T { replace(self, src) }
        #[inline] pub const unsafe fn swap(self, with: *mut T) { swap(self, with) }
    }
    impl<T> Default for *const T { #[inline] fn default() -> Self { null() } } impl<T> Default for *mut T { #[inline] fn default() -> Self { null_mut() } }
    macro_rules! raw { ($($P:ty;)*) => { $(
        impl<T: ?Sized> PartialEq for $P { #[inline] fn eq(&self, o: &$P) -> bool { *self == *o } } impl<T: ?Sized> Eq for $P {}
        impl<T: ?Sized> PartialOrd for $P { #[inline] fn partial_cmp(&self, o: &$P) -> Option<Ordering> { Some(self.cmp(o)) } }
        impl<T: ?Sized> Ord for $P { #[inline] fn cmp(&self, o: &$P) -> Ordering { if *self < *o { Ordering::Less } else if *self == *o { Ordering::Equal } else { Ordering::Greater } } }
        impl<T: ?Sized> super::hash::Hash for $P { #[inline] fn hash<H: super::hash::Hasher>(&self, state: &mut H) {
            state.write_usize(*self as *const () as usize);
            // The length or the address of the vtable.
            if super::mem::size_of::<$P>() > super::mem::size_of::<usize>() { state.write_usize(unsafe { *(self as *const $P as *const usize).add(1) }) }
        } }
    )* } }
    raw! { *const T; *mut T; }
    #[lang = "non_null"] #[repr(transparent)] pub struct NonNull<T: ?Sized> { pointer: *const T }
    impl<T: ?Sized> !Send for NonNull<T> {} impl<T: ?Sized> !Sync for NonNull<T> {}
    impl<T: ?Sized> Copy for NonNull<T> {}
    impl<T: ?Sized> Clone for NonNull<T> { #[inline] fn clone(&self) -> Self { *self } }
    impl<T: ?Sized> PartialEq for NonNull<T> { #[inline] fn eq(&self, o: &Self) -> bool { self.pointer == o.pointer } }
    impl<T: ?Sized> Eq for NonNull<T> {}
    impl<T: ?Sized> PartialOrd for NonNull<T> { #[inline] fn partial_cmp(&self, o: &Self) -> Option<Ordering> { self.pointer.partial_cmp(&o.pointer) } }
    impl<T: ?Sized> Ord for NonNull<T> { #[inline] fn cmp(&self, o: &Self) -> Ordering { self.pointer.cmp(&o.pointer) } }
    impl<T: ?Sized> super::hash::Hash for NonNull<T> { #[inline] fn hash<H: super::hash::Hasher>(&self, state: &mut H) { self.pointer.hash(state) } }
    impl<T: ?Sized> super::fmt::Debug for NonNull<T> { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { super::fmt::Pointer::fmt(&self.as_ptr(), f) } }
    impl<T: ?Sized> super::fmt::Pointer for NonNull<T> { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { super::fmt::Pointer::fmt(&self.as_ptr(), f) } }
    impl<T: ?Sized> NonNull<T> {
        #[inline] pub const unsafe fn new_unchecked(ptr: *mut T) -> NonNull<T> { NonNull { pointer: ptr as *const T } }
        #[inline] pub const fn new(ptr: *mut T) -> Option<NonNull<T>> { if ptr.is_null() { None } else { Some(NonNull { pointer: ptr as *const T }) } }
        #[inline] pub const fn from_ref(r: &T) -> NonNull<T> { NonNull { pointer: r } }
        #[inline] pub const fn from_mut(r: &mut T) -> NonNull<T> { NonNull { pointer: r } }
        #[inline] pub const fn as_ptr(self) -> *mut T { self.pointer as *mut T }
        #[inline] pub const unsafe fn as_ref<'a>(&self) -> &'a T { &*self.pointer }
        #[inline] pub const unsafe fn as_mut<'a>(&mut self) -> &'a mut T { &mut *(self.pointer as *mut T) }
        #[inline] pub const fn cast<U>(self) -> NonNull<U> { NonNull { pointer: self.pointer as *const U } }
        #[inline] pub unsafe fn drop_in_place(self) { drop_in_place(self.as_ptr()) }
    }
    impl<T> NonNull<T> {
        #[inline] pub const fn dangling() -> NonNull<T> { NonNull { pointer: dangling() } }
        #[inline] pub const unsafe fn add(self, count: usize) -> NonNull<T> { NonNull { pointer: self.pointer.add(count) } }
        #[inline] pub const unsafe fn sub(self, count: usize) -> NonNull<T> { NonNull { pointer: self.pointer.sub(count) } }
        #[inline] pub const unsafe fn offset(self, count: isize) -> NonNull<T> { NonNull { pointer: self.pointer.offset(count) } }
        #[inline] pub const unsafe fn read(self) -> T { self.pointer.read() }
        #[inline] pub const unsafe fn write(self, val: T) { self.as_ptr().write(val) }
        #[inline] pub const unsafe fn byte_add(self, count: usize) -> Self { NonNull { pointer: self.pointer.byte_add(count) } }
        #[inline] pub const unsafe fn byte_sub(self, count: usize) -> Self { NonNull { pointer: self.pointer.byte_sub(count) } }
        #[inline] pub const unsafe fn byte_offset(self, count: isize) -> Self { NonNull { pointer: self.pointer.byte_offset(count) } }
        #[inline] pub const unsafe fn offset_from(self, origin: NonNull<T>) -> isize { self.pointer.offset_from(origin.pointer) }
        #[inline] pub const unsafe fn offset_from_unsigned(self, origin: NonNull<T>) -> usize { self.pointer.offset_from_unsigned(origin.pointer) }
        #[inline] pub const unsafe fn byte_offset_from<U>(self, origin: NonNull<U>) -> isize { self.pointer.byte_offset_from(origin.pointer) }
        #[inline] pub const unsafe fn byte_offset_from_unsigned<U>(self, origin: NonNull<U>) -> usize { self.pointer.byte_offset_from(origin.pointer) as usize }
        #[inline] pub unsafe fn read_volatile(self) -> T { self.pointer.read_volatile() }
        #[inline] pub const unsafe fn read_unaligned(self) -> T { self.pointer.read_unaligned() }
        #[inline] pub unsafe fn write_volatile(self, val: T) { self.as_ptr().write_volatile(val) }
        #[inline] pub const unsafe fn write_unaligned(self, val: T) { self.as_ptr().write_unaligned(val) }
        #[inline] pub const unsafe fn copy_to(self, dest: NonNull<T>, count: usize) { copy(self.pointer, dest.as_ptr(), count) }
        #[inline] pub const unsafe fn copy_to_nonoverlapping(self, dest: NonNull<T>, count: usize) { copy_nonoverlapping(self.pointer, dest.as_ptr(), count) }
        #[inline] pub const unsafe fn copy_from(self, src: NonNull<T>, count: usize) { copy(src.pointer, self.as_ptr(), count) }
        #[inline] pub const unsafe fn copy_from_nonoverlapping(self, src: NonNull<T>, count: usize) { copy_nonoverlapping(src.pointer, self.as_ptr(), count) }
        #[inline] pub const unsafe fn replace(self, src: T) -> T { replace(self.as_ptr(), src) }
        #[inline] pub const unsafe fn swap(self, with: NonNull<T>) { swap(self.as_ptr(), with.as_ptr()) }
        #[inline] pub fn align_offset(self, align: usize) -> usize { self.pointer.align_offset(align) }
        #[inline] pub fn is_aligned(self) -> bool { self.pointer.is_aligned() }
        #[inline] pub fn addr(self) -> super::num::NonZero<usize> { unsafe { super::num::NonZero::new_unchecked(self.pointer as usize) } }
        #[inline] pub fn expose_provenance(self) -> super::num::NonZero<usize> { self.addr() }
        #[inline] pub fn with_addr(self, addr: super::num::NonZero<usize>) -> Self { NonNull { pointer: addr.get() as *const T } }
        #[inline] pub fn map_addr(self, f: impl FnOnce(super::num::NonZero<usize>) -> super::num::NonZero<usize>) -> Self { self.with_addr(f(self.addr())) }
        #[inline] pub const fn without_provenance(addr: super::num::NonZero<usize>) -> Self { NonNull { pointer: without_provenance(addr.get()) } }
        #[inline] pub fn with_exposed_provenance(addr: super::num::NonZero<usize>) -> Self { NonNull { pointer: addr.get() as *const T } }
    }
    impl<T> NonNull<T> {
        #[inline] pub const fn cast_array<const N: usize>(self) -> NonNull<[T; N]> { self.cast() }
        #[inline] pub const fn cast_slice(self, len: usize) -> NonNull<[T]> { NonNull { pointer: slice_from_raw_parts(self.pointer, len) } }
        #[inline] pub const unsafe fn write_bytes(self, val: u8, count: usize) { write_bytes(self.as_ptr(), val, count) }
    }
    impl<T> *mut super::mem::MaybeUninit<T> { #[inline] pub const fn cast_init(self) -> *mut T { self as *mut T } }
    impl<T> *const super::mem::MaybeUninit<T> { #[inline] pub const fn cast_init(self) -> *const T { self as *const T } }
    impl<T> NonNull<[T]> {
        #[inline] pub const fn slice_from_raw_parts(data: NonNull<T>, len: usize) -> Self { data.cast_slice(len) }
        #[inline] pub const fn len(self) -> usize { unsafe { (&*self.pointer).len() } }
        #[inline] pub const fn is_empty(self) -> bool { self.len() == 0 }
        #[inline] pub const fn as_non_null_ptr(self) -> NonNull<T> { NonNull { pointer: self.pointer as *const T } }
        #[inline] pub const fn as_mut_ptr(self) -> *mut T { self.pointer as *mut T }
    }
    impl<T: ?Sized + super::marker::Unsize<U>, U: ?Sized> super::ops::CoerceUnsized<NonNull<U>> for NonNull<T> {} impl<T: ?Sized + super::marker::Unsize<U>, U: ?Sized> super::ops::DispatchFromDyn<NonNull<U>> for NonNull<T> {}
    impl<T: ?Sized> From<&mut T> for NonNull<T> { #[inline] fn from(r: &mut T) -> Self { NonNull::from_mut(r) } }
    impl<T: ?Sized> From<&T> for NonNull<T> { #[inline] fn from(r: &T) -> Self { NonNull::from_ref(r) } }
}
pub mod panic {
    use super::{mem::MaybeUninit, ptr, sync::atomic::{AtomicU32, Ordering::*}};
    /// As `rt_report` writes it.
    #[lang = "Location"] #[repr(C)] #[derive(Copy, Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)] pub struct Location<'a> { file: &'a str, line: u32, col: u32 }
    /// Those that `caller` was asked for, by a hash of where they are. When there is no more room it says nothing about others.
    const PLACES: usize = 4096;
    static mut KNOWN: [MaybeUninit<Location<'static>>; PLACES] = [const { MaybeUninit::uninit() }; PLACES];
    /// 1: being written, 2: done.
    static STATE: [AtomicU32; PLACES] = [const { AtomicU32::new(0) }; PLACES];
    static NOWHERE: Location<'static> = Location { file: "<unknown>", line: 0, col: 0 };
    /// The place of the caller of the fn that calls this, which is `track_caller`; without `out` the beginning of the message of a panic there is printed.
    #[allow(unused)] unsafe fn locate(out: *mut Location<'static>) {}
    /// Ends the program without a word.
    fn stop() -> ! { loop {} }
    impl<'a> Location<'a> {
        pub const fn file(&self) -> &'a str { self.file } pub const fn line(&self) -> u32 { self.line } pub const fn column(&self) -> u32 { self.col }
        /// Its body is only for callers that are `track_caller`.
        #[track_caller]
        pub const fn caller() -> &'static Location<'static> {
            let mut l = NOWHERE;
            unsafe { locate(&mut l); }
            l.keep()
        }
        /// As `rt_report` gives it, for good.
        pub(crate) fn of(file: &'static str, line: u32, col: u32) -> &'static Location<'static> { Location { file, line, col }.keep() }
        const fn keep(self) -> &'static Location<'static> where 'a: 'static {
            let l = self;
            let mut i = l.file.as_ptr() as usize ^ l.line as usize * 31 ^ l.col as usize * 1999;
            for _ in 0..PLACES {
                i = (i + 1) % PLACES;
                let p = unsafe { &raw mut KNOWN[i] as *mut Location<'static> };
                if STATE[i].compare_exchange(0, 1, Relaxed, Relaxed).is_ok() { unsafe { p.write(l); } STATE[i].store(2, Release); return unsafe { &*p }; }
                while STATE[i].load(Acquire) != 2 {}
                let q = unsafe { &*p };
                if ptr::eq(q.file, l.file) && q.line == l.line && q.col == l.col { return q; }
            }
            &NOWHERE
        }
        /// A panic with a message that has arguments.
        #[track_caller] #[cold] #[inline(never)] fn panic_fmt(message: super::fmt::Arguments<'_>) -> ! {
            #[cfg(panic = "unwind")] unsafe { let mut l = NOWHERE; locate(&mut l); crate::unwind_::begin(&message, &l); }
            unsafe { locate(ptr::null_mut()); }
            // The note comes from the runtime, which knows whether it was written before.
            #[cfg(unix)] super::stdio::tell(message);
            #[cfg(not(unix))] super::stdio::tell(format_args!("{message}\nnote: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n"));
            stop()
        }
    }
    impl super::fmt::Display for Location<'_> { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { write!(f, "{}:{}:{}", self.file, self.line, self.col) } }
    pub use crate::unwind_::{catch_unwind, panic_any, resume_unwind};
    #[cfg(panic = "unwind")] pub use crate::unwind_::{set_hook, take_hook, PanicHookInfo, PanicHookInfo as PanicInfo};
    pub use self::unwind_safe::{AssertUnwindSafe, RefUnwindSafe, UnwindSafe};
    pub mod unwind_safe {
        use crate::{cell::UnsafeCell, future_::Future, pin_::Pin, task_::{Context, Poll}, ops::{Deref, DerefMut}, ptr::NonNull};
        #[lang = "unwind_safe"] pub auto trait UnwindSafe {}
        #[lang = "ref_unwind_safe"] pub auto trait RefUnwindSafe {}
        pub struct AssertUnwindSafe<T>(pub T);
        impl<T: ?Sized> !UnwindSafe for &mut T {}
        impl<T: RefUnwindSafe + ?Sized> UnwindSafe for &T {} impl<T: RefUnwindSafe + ?Sized> UnwindSafe for *const T {} impl<T: RefUnwindSafe + ?Sized> UnwindSafe for *mut T {} impl<T: RefUnwindSafe + ?Sized> UnwindSafe for NonNull<T> {}
        impl<T> UnwindSafe for AssertUnwindSafe<T> {}
        // Of alloc and std, whose text comes without them.
        impl<T: UnwindSafe + ?Sized, A: crate::alloc::Allocator + UnwindSafe> UnwindSafe for crate::boxed::Box<T, A> {}
        impl<T: RefUnwindSafe + ?Sized, A: crate::alloc::Allocator + UnwindSafe + RefUnwindSafe> UnwindSafe for crate::rc::Rc<T, A> {} impl<T: RefUnwindSafe + ?Sized, A: crate::alloc::Allocator + RefUnwindSafe> RefUnwindSafe for crate::rc::Rc<T, A> {}
        impl<T: RefUnwindSafe + ?Sized, A: crate::alloc::Allocator + UnwindSafe + RefUnwindSafe> UnwindSafe for crate::sync::Arc<T, A> {} impl UnwindSafe for crate::sync::Once {} impl RefUnwindSafe for crate::sync::Once {}
        impl<T: ?Sized> !RefUnwindSafe for UnsafeCell<T> {}
        impl<T> RefUnwindSafe for AssertUnwindSafe<T> {}
        impl<R, F: FnOnce() -> R> FnOnce<()> for AssertUnwindSafe<F> { type Output = R; extern "rust-call" fn call_once(self, _: ()) -> R { (self.0)() } }
        impl<F: Future> Future for AssertUnwindSafe<F> { type Output = F::Output; fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> { unsafe { Pin::new_unchecked(&mut self.get_unchecked_mut().0) }.poll(cx) } }
        impl<T> Deref for AssertUnwindSafe<T> { type Target = T; fn deref(&self) -> &T { &self.0 } }
        impl<T> DerefMut for AssertUnwindSafe<T> { fn deref_mut(&mut self) -> &mut T { &mut self.0 } }
    }
}
pub mod pin { pub use crate::pin_::*; pub use crate::__pin as pin; }
pub mod task { pub use crate::task_::*; pub use crate::__ready as ready; }
pub use crate::future_ as future;
/// From alloc. A box is dropped by the compiler: what is in it, by `BoxDrop`, or after a move out of `*b` the memory alone, by `Drop`.
pub mod option {
    pub use crate::option_::{Iter, IterMut, IntoIter};
    use self::Option::*;
    impl bool { #[inline] pub fn then<T, F: FnOnce() -> T>(self, f: F) -> Option<T> { if self { Some(f()) } else { None } } #[inline] pub fn then_some<T>(self, t: T) -> Option<T> { if self { Some(t) } else { None } } }
    #[lang = "Option"] #[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)] pub enum Option<T> { None, Some(T) }
    impl<T> Option<T> {
        #[inline] pub const fn is_some(&self) -> bool { matches!(*self, Some(_)) }
        #[inline] pub const fn is_none(&self) -> bool { !self.is_some() }
        #[inline] pub fn is_some_and<F: FnOnce(T) -> bool>(self, f: F) -> bool { match self { None => false, Some(x) => f(x) } }
        #[inline] pub fn is_none_or<F: FnOnce(T) -> bool>(self, f: F) -> bool { match self { None => true, Some(x) => f(x) } }
        #[inline] pub const fn as_ref(&self) -> Option<&T> { match *self { Some(ref x) => Some(x), None => None } }
        #[inline] pub(crate) const fn len(&self) -> usize { self.is_some() as usize }
        #[inline] pub const fn as_mut(&mut self) -> Option<&mut T> { match *self { Some(ref mut x) => Some(x), None => None } }
        #[inline] #[track_caller] pub const fn expect(self, msg: &str) -> T { match self { Some(x) => x, None => panic!("{}", msg) } }
        #[inline] pub const unsafe fn unwrap_unchecked(self) -> T { match self { Some(x) => x, None => super::hint::unreachable_unchecked() } }
        #[inline] #[track_caller] pub const fn unwrap(self) -> T { match self { Some(x) => x, None => panic!("called `Option::unwrap()` on a `None` value") } }
        #[inline] pub fn unwrap_or(self, default: T) -> T { match self { Some(x) => x, None => default } }
        #[inline] pub fn unwrap_or_else<F: FnOnce() -> T>(self, f: F) -> T { match self { Some(x) => x, None => f() } }
        #[inline] pub fn unwrap_or_default(self) -> T where T: Default { match self { Some(x) => x, None => T::default() } }
        #[inline] pub fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Option<U> { match self { Some(x) => Some(f(x)), None => None } }
        #[inline] pub fn map_or<U, F: FnOnce(T) -> U>(self, default: U, f: F) -> U { match self { Some(x) => f(x), None => default } }
        #[inline] pub fn map_or_else<U, D: FnOnce() -> U, F: FnOnce(T) -> U>(self, default: D, f: F) -> U { match self { Some(x) => f(x), None => default() } }
        #[inline] pub fn ok_or<E>(self, err: E) -> Result<T, E> { match self { Some(x) => Ok(x), None => Err(err) } }
        #[inline] pub fn ok_or_else<E, F: FnOnce() -> E>(self, err: F) -> Result<T, E> { match self { Some(x) => Ok(x), None => Err(err()) } }
        #[inline] pub fn and<U>(self, b: Option<U>) -> Option<U> { match self { Some(_) => b, None => None } }
        #[inline] pub fn and_then<U, F: FnOnce(T) -> Option<U>>(self, f: F) -> Option<U> { match self { Some(x) => f(x), None => None } }
        #[inline] pub fn filter<P: FnOnce(&T) -> bool>(self, p: P) -> Self { if let Some(x) = self { if p(&x) { return Some(x); } } None }
        #[inline] pub fn or(self, b: Option<T>) -> Option<T> { match self { None => b, x => x } }
        #[inline] pub fn or_else<F: FnOnce() -> Option<T>>(self, f: F) -> Option<T> { match self { None => f(), x => x } }
        #[inline] pub const fn take(&mut self) -> Option<T> { super::mem::replace(self, None) }
        #[inline] pub const fn replace(&mut self, value: T) -> Option<T> { super::mem::replace(self, Some(value)) }
        #[inline] pub fn insert(&mut self, value: T) -> &mut T { *self = Some(value); match *self { Some(ref mut x) => x, None => panic!() } }
        #[inline] pub fn get_or_insert_with<F: FnOnce() -> T>(&mut self, f: F) -> &mut T { if self.is_none() { *self = Some(f()); } match *self { Some(ref mut x) => x, None => panic!() } }
    }
    impl<T: Copy> Option<&T> { #[inline] pub const fn copied(self) -> Option<T> { match self { Some(x) => Some(*x), None => None } } }
    impl<T: Clone> Option<&T> { #[inline] pub fn cloned(self) -> Option<T> { match self { Some(x) => Some(x.clone()), None => None } } }
    impl<T> Default for Option<T> { #[inline] fn default() -> Option<T> { None } }
    impl<T> From<T> for Option<T> { #[inline] fn from(x: T) -> Option<T> { Some(x) } }
}
pub mod result {
    pub use crate::result_::{Iter, IterMut, IntoIter};
    #[cold] #[inline(never)] #[track_caller] pub(crate) fn failed(msg: &str, error: &dyn Debug) -> ! { panic!("{msg}: {error:?}") }
    use core::fmt::Debug;
    use self::Result::*;
    #[lang = "Result"] #[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)] #[must_use] pub enum Result<T, E> { Ok(T), Err(E) }
    impl<T, E> Result<T, E> {
        #[inline] pub const fn is_ok(&self) -> bool { matches!(*self, Ok(_)) }
        #[inline] pub const fn is_err(&self) -> bool { !self.is_ok() }
        #[inline] pub fn ok(self) -> Option<T> { match self { Ok(x) => Some(x), Err(_) => None } }
        #[inline] pub fn err(self) -> Option<E> { match self { Ok(_) => None, Err(x) => Some(x) } }
        #[inline] pub const fn as_ref(&self) -> Result<&T, &E> { match *self { Ok(ref x) => Ok(x), Err(ref x) => Err(x) } }
        #[inline] pub const fn as_mut(&mut self) -> Result<&mut T, &mut E> { match *self { Ok(ref mut x) => Ok(x), Err(ref mut x) => Err(x) } }
        #[inline] pub fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Result<U, E> { match self { Ok(x) => Ok(f(x)), Err(e) => Err(e) } }
        #[inline] pub fn map_or<U, F: FnOnce(T) -> U>(self, default: U, f: F) -> U { match self { Ok(x) => f(x), Err(_) => default } }
        #[inline] pub fn map_err<G, O: FnOnce(E) -> G>(self, f: O) -> Result<T, G> { match self { Ok(x) => Ok(x), Err(e) => Err(f(e)) } }
        #[inline] pub fn and_then<U, F: FnOnce(T) -> Result<U, E>>(self, f: F) -> Result<U, E> { match self { Ok(x) => f(x), Err(e) => Err(e) } }
        #[inline] pub fn or_else<G, F: FnOnce(E) -> Result<T, G>>(self, f: F) -> Result<T, G> { match self { Ok(x) => Ok(x), Err(e) => f(e) } }
        #[inline] pub fn unwrap_or(self, default: T) -> T { match self { Ok(x) => x, Err(_) => default } }
        #[inline] pub fn unwrap_or_else<F: FnOnce(E) -> T>(self, f: F) -> T { match self { Ok(x) => x, Err(e) => f(e) } }
        #[inline] pub fn unwrap_or_default(self) -> T where T: Default { match self { Ok(x) => x, Err(_) => T::default() } }
        #[inline] #[track_caller] pub fn unwrap(self) -> T where E: Debug { match self { Ok(x) => x, Err(e) => failed("called `Result::unwrap()` on an `Err` value", &e) } }
        #[inline] #[track_caller] pub fn expect(self, msg: &str) -> T where E: Debug { match self { Ok(x) => x, Err(e) => failed(msg, &e) } }
        #[inline] pub unsafe fn unwrap_unchecked(self) -> T { match self { Ok(x) => x, Err(_) => super::hint::unreachable_unchecked() } }
        #[inline] #[track_caller] pub fn unwrap_err(self) -> E where T: Debug { match self { Ok(x) => failed("called `Result::unwrap_err()` on an `Ok` value", &x), Err(e) => e } }
    }
}
mod slice_ {
    impl<T> [T] {
        #[inline] pub const fn is_empty(&self) -> bool { self.len() == 0 }
        #[inline] pub const fn as_ptr(&self) -> *const T { self as *const [T] as *const T }
        #[inline] pub const fn as_mut_ptr(&mut self) -> *mut T { self as *mut [T] as *mut T }
        #[inline] pub fn iter(&self) -> Iter<'_, T> { Iter { p: if self.len() == 0 { 0 as *const T } else { &self[0] as *const T }, n: self.len(), of: crate::marker::PhantomData } }
        #[inline] pub fn iter_mut(&mut self) -> IterMut<'_, T> { let n = self.len(); IterMut { p: if n == 0 { 0 as *mut T } else { &mut self[0] as *mut T }, n, of: crate::marker::PhantomData } }
        #[inline] pub const fn first(&self) -> Option<&T> { if self.len() == 0 { None } else { Some(&self[0]) } }
        #[inline] pub const fn last(&self) -> Option<&T> { let n = self.len(); if n == 0 { None } else { Some(&self[n - 1]) } }
        #[track_caller] pub const fn swap(&mut self, a: usize, b: usize) { unsafe { let p = &mut self[a] as *mut T; let q = &mut self[b] as *mut T; let x = p.read(); p.write(q.read()); q.write(x); } }
        pub const fn reverse(&mut self) { let n = self.len(); let mut i = 0; while i < n / 2 { self.swap(i, n - 1 - i); i += 1; } }
        pub fn contains(&self, x: &T) -> bool where T: PartialEq { for i in 0..self.len() { if self[i] == *x { return true; } } false }
        pub fn fill(&mut self, v: T) where T: Clone { for i in 0..self.len() { self[i] = v.clone(); } }
    }
    #[inline] pub const unsafe fn from_raw_parts<'a, T>(data: *const T, len: usize) -> &'a [T] { &*super::ptr::slice_from_raw_parts(data, len) }
    #[inline] pub const unsafe fn from_raw_parts_mut<'a, T>(data: *mut T, len: usize) -> &'a mut [T] { &mut *super::ptr::slice_from_raw_parts_mut(data, len) }
    #[inline] pub const fn from_ref<T>(s: &T) -> &[T] { unsafe { from_raw_parts(s, 1) } }
    #[inline] pub const fn from_mut<T>(s: &mut T) -> &mut [T] { unsafe { from_raw_parts_mut(s, 1) } }
    // The intrinsic of the real core.
    pub(crate) trait Pick { type Out; unsafe fn pick(self, i: usize) -> Self::Out; }
    impl<'a, T> Pick for &'a [T] { type Out = &'a T; #[inline] unsafe fn pick(self, i: usize) -> &'a T { &*self.as_ptr().add(i) } }
    impl<'a, T> Pick for &'a mut [T] { type Out = &'a mut T; #[inline] unsafe fn pick(self, i: usize) -> &'a mut T { &mut *self.as_mut_ptr().add(i) } }
    impl<T> Pick for *const [T] { type Out = *const T; #[inline] unsafe fn pick(self, i: usize) -> *const T { (self as *const T).add(i) } }
    impl<T> Pick for *mut [T] { type Out = *mut T; #[inline] unsafe fn pick(self, i: usize) -> *mut T { (self as *mut T).add(i) } }
    #[inline] pub(crate) unsafe fn slice_get_unchecked<P: Pick>(p: P, i: usize) -> P::Out { p.pick(i) }
    pub struct Iter<'a, T> { p: *const T, n: usize, of: crate::marker::PhantomData<&'a T> }
    pub struct IterMut<'a, T> { p: *mut T, n: usize, of: crate::marker::PhantomData<&'a mut T> }
    unsafe impl<T: Sync> Send for Iter<'_, T> {} unsafe impl<T: Sync> Sync for Iter<'_, T> {} unsafe impl<T: Send> Send for IterMut<'_, T> {} unsafe impl<T: Sync> Sync for IterMut<'_, T> {}
    impl<'a, T> Iter<'a, T> { pub const fn as_slice(&self) -> &'a [T] { if self.n == 0 { &[] } else { unsafe { from_raw_parts(self.p, self.n) } } } }
    impl<'a, T> IterMut<'a, T> { pub fn as_slice(&self) -> &[T] { self.rest() } pub fn as_mut_slice(&mut self) -> &mut [T] { unsafe { from_raw_parts_mut(self.p, self.n) } } pub(crate) fn rest(&self) -> &[T] { unsafe { from_raw_parts(self.p, self.n) } } pub fn into_slice(self) -> &'a mut [T] { if self.n == 0 { &mut [] } else { unsafe { from_raw_parts_mut(self.p, self.n) } } } }
    impl<'a, T> Clone for Iter<'a, T> { #[inline] fn clone(&self) -> Self { Iter { p: self.p, n: self.n, of: crate::marker::PhantomData } } }
    impl<'a, T> Iterator for Iter<'a, T> { type Item = &'a T;
        #[inline] fn next(&mut self) -> Option<&'a T> { if self.n == 0 { None } else { unsafe { let p = self.p; self.p = p.add(1); self.n -= 1; Some(&*p) } } }
        #[inline] fn size_hint(&self) -> (usize, Option<usize>) { (self.n, Some(self.n)) } }
    impl<'a, T> DoubleEndedIterator for Iter<'a, T> { #[inline] fn next_back(&mut self) -> Option<&'a T> { if self.n == 0 { None } else { unsafe { self.n -= 1; Some(&*self.p.add(self.n)) } } } }
    impl<'a, T> Default for Iter<'a, T> { fn default() -> Self { (&[]).into_iter() } } impl<'a, T> Default for IterMut<'a, T> { fn default() -> Self { (&mut []).into_iter() } }
    impl<'a, T> ExactSizeIterator for Iter<'a, T> { #[inline] fn len(&self) -> usize { self.n } }
    impl<'a, T> ExactSizeIterator for IterMut<'a, T> { #[inline] fn len(&self) -> usize { self.n } }
    impl<'a, T> Iterator for IterMut<'a, T> { type Item = &'a mut T;
        #[inline] fn next(&mut self) -> Option<&'a mut T> { if self.n == 0 { None } else { unsafe { let p = self.p; self.p = p.add(1); self.n -= 1; Some(&mut *p) } } }
        #[inline] fn size_hint(&self) -> (usize, Option<usize>) { (self.n, Some(self.n)) } }
    impl<'a, T> DoubleEndedIterator for IterMut<'a, T> { #[inline] fn next_back(&mut self) -> Option<&'a mut T> { if self.n == 0 { None } else { unsafe { self.n -= 1; Some(&mut *self.p.add(self.n)) } } } }
    impl<'a, T> IntoIterator for &'a [T] { type Item = &'a T; type IntoIter = Iter<'a, T>; #[inline] fn into_iter(self) -> Iter<'a, T> { self.iter() } }
    impl<'a, T> IntoIterator for &'a mut [T] { type Item = &'a mut T; type IntoIter = IterMut<'a, T>; #[inline] fn into_iter(self) -> IterMut<'a, T> { self.iter_mut() } }
}
pub mod iter {
    use super::{cmp::Ordering, fmt::Debug, ops::{ControlFlow, Try}};
    pub use crate::iter_more::*;
    /// Those that go on giving `None`.
    pub trait FusedIterator: Iterator {}
    #[lang = "iterator"] pub const trait Iterator {
        type Item;
        #[lang = "next"] fn next(&mut self) -> Option<Self::Item>;
        #[inline] fn size_hint(&self) -> (usize, Option<usize>) { (0, None) }
        #[rustc_inherit_overflow_checks] fn count(self) -> usize where Self: Sized { let mut n = 0; let mut it = self; while let Some(_) = it.next() { n += 1; } n }
        fn last(self) -> Option<Self::Item> where Self: Sized { let mut r = None; let mut it = self; while let Some(x) = it.next() { r = Some(x); } r }
        fn nth(&mut self, n: usize) -> Option<Self::Item> { let mut i = 0; while i < n { if self.next().is_none() { return None; } i += 1; } self.next() }
        #[inline] fn map<B, F: FnMut(Self::Item) -> B>(self, f: F) -> Map<Self, F> where Self: Sized { Map { iter: self, f } }
        #[inline] fn filter<P: FnMut(&Self::Item) -> bool>(self, predicate: P) -> Filter<Self, P> where Self: Sized { Filter { iter: self, predicate } }
        #[inline] fn filter_map<B, F: FnMut(Self::Item) -> Option<B>>(self, f: F) -> FilterMap<Self, F> where Self: Sized { FilterMap { iter: self, f } }
        #[inline] fn flat_map<U: IntoIterator, F: FnMut(Self::Item) -> U>(self, f: F) -> FlatMap<Self, U, F> where Self: Sized { FlatMap { iter: self.fuse(), f, front: None, back: None } }
        #[inline] fn enumerate(self) -> Enumerate<Self> where Self: Sized { Enumerate { iter: self, count: 0 } }
        #[inline] fn zip<U: IntoIterator>(self, other: U) -> Zip<Self, U::IntoIter> where Self: Sized { Zip { a: self, b: other.into_iter() } }
        #[inline] fn chain<U: IntoIterator<Item = Self::Item>>(self, other: U) -> Chain<Self, U::IntoIter> where Self: Sized { Chain { a: Some(self), b: Some(other.into_iter()) } }
        #[inline] fn rev(self) -> Rev<Self> where Self: Sized + DoubleEndedIterator { Rev { iter: self } }
        #[inline] fn take(self, n: usize) -> Take<Self> where Self: Sized { Take { iter: self, n } }
        #[inline] fn skip(self, n: usize) -> Skip<Self> where Self: Sized { Skip { iter: self, n } }
        #[inline] fn take_while<P: FnMut(&Self::Item) -> bool>(self, predicate: P) -> TakeWhile<Self, P> where Self: Sized { TakeWhile { iter: self, done: false, predicate } }
        #[inline] fn peekable(self) -> Peekable<Self> where Self: Sized { Peekable { iter: self, peeked: None } }
        #[inline] fn copied<'a, T: Copy>(self) -> Copied<Self> where Self: Sized + Iterator<Item = &'a T> { Copied { it: self } }
        #[inline] fn cloned<'a, T: Clone>(self) -> Cloned<Self> where Self: Sized + Iterator<Item = &'a T> { Cloned { it: self } }
        #[inline] fn fold<B, F: FnMut(B, Self::Item) -> B>(self, init: B, f: F) -> B where Self: Sized { let mut f = f; let mut it = self; let mut acc = init; while let Some(x) = it.next() { acc = f(acc, x); } acc }
        #[inline] fn for_each<F: FnMut(Self::Item)>(self, f: F) where Self: Sized { let mut f = f; let mut it = self; while let Some(x) = it.next() { f(x); } }
        #[inline] fn all<F: FnMut(Self::Item) -> bool>(&mut self, f: F) -> bool where Self: Sized { let mut f = f; while let Some(x) = self.next() { if !f(x) { return false; } } true }
        #[inline] fn any<F: FnMut(Self::Item) -> bool>(&mut self, f: F) -> bool where Self: Sized { let mut f = f; while let Some(x) = self.next() { if f(x) { return true; } } false }
        #[inline] fn find<P: FnMut(&Self::Item) -> bool>(&mut self, p: P) -> Option<Self::Item> where Self: Sized { let mut p = p; while let Some(x) = self.next() { if p(&x) { return Some(x); } } None }
        fn is_sorted(self) -> bool where Self: Sized, Self::Item: PartialOrd { self.is_sorted_by(|a, b| a <= b) }
        fn is_sorted_by<F: FnMut(&Self::Item, &Self::Item) -> bool>(self, compare: F) -> bool where Self: Sized { let mut compare = compare; let mut it = self; let mut last = match it.next() { Some(x) => x, None => return true }; while let Some(x) = it.next() { if !compare(&last, &x) { return false; } last = x; } true }
        #[inline] fn is_sorted_by_key<F: FnMut(Self::Item) -> K, K: PartialOrd>(self, f: F) -> bool where Self: Sized { self.map(f).is_sorted() }
        #[inline] fn rposition<P: FnMut(Self::Item) -> bool>(&mut self, predicate: P) -> Option<usize> where Self: Sized + ExactSizeIterator + DoubleEndedIterator { let mut p = predicate; let mut i = self.len(); while let Some(x) = self.next_back() { i -= 1; if p(x) { return Some(i); } } None }
        #[inline] fn position<P: FnMut(Self::Item) -> bool>(&mut self, p: P) -> Option<usize> where Self: Sized { let mut p = p; let mut i = 0; while let Some(x) = self.next() { if p(x) { return Some(i); } i += 1; } None }
        fn max(self) -> Option<Self::Item> where Self: Sized, Self::Item: Ord { let mut it = self; let mut r = match it.next() { Some(x) => x, None => return None }; while let Some(x) = it.next() { r = r.max(x); } Some(r) }
        #[inline] fn step_by(self, step: usize) -> StepBy<Self> where Self: Sized { assert!(step != 0); StepBy { iter: self, step_minus_one: step - 1, first_take: true } }
        fn cmp<I: IntoIterator<Item = Self::Item>>(self, other: I) -> super::cmp::Ordering where Self::Item: Ord, Self: Sized { let (mut a, mut b) = (self, other.into_iter()); loop { let (x, y) = (a.next(), b.next()); match (x, y) { (None, None) => return super::cmp::Ordering::Equal, (None, _) => return super::cmp::Ordering::Less, (_, None) => return super::cmp::Ordering::Greater, (Some(x), Some(y)) => match x.cmp(&y) { super::cmp::Ordering::Equal => {} o => return o } } } }
        fn min(self) -> Option<Self::Item> where Self: Sized, Self::Item: Ord { let mut it = self; let mut r = match it.next() { Some(x) => x, None => return None }; while let Some(x) = it.next() { r = r.min(x); } Some(r) }
        #[inline] fn sum<S: Sum<Self::Item>>(self) -> S where Self: Sized { S::sum(self) }
        #[inline] fn product<P: Product<Self::Item>>(self) -> P where Self: Sized { P::product(self) }
        #[inline] fn by_ref(&mut self) -> &mut Self where Self: Sized { self }
        #[inline] fn skip_while<P: FnMut(&Self::Item) -> bool>(self, predicate: P) -> SkipWhile<Self, P> where Self: Sized { SkipWhile { iter: self, flag: false, predicate } }
        #[inline] fn map_while<B, P: FnMut(Self::Item) -> Option<B>>(self, predicate: P) -> MapWhile<Self, P> where Self: Sized { MapWhile { iter: self, predicate } }
        #[inline] fn scan<St, B, F: FnMut(&mut St, Self::Item) -> Option<B>>(self, initial_state: St, f: F) -> Scan<Self, St, F> where Self: Sized { Scan { iter: self, f, state: initial_state } }
        #[inline] fn flatten(self) -> Flatten<Self> where Self: Sized, Self::Item: IntoIterator { Flatten { iter: self.fuse(), front: None, back: None } }
        #[inline] fn fuse(self) -> Fuse<Self> where Self: Sized { Fuse { iter: Some(self) } }
        #[inline] fn inspect<F: FnMut(&Self::Item)>(self, f: F) -> Inspect<Self, F> where Self: Sized { Inspect { iter: self, f } }
        #[inline] fn cycle(self) -> Cycle<Self> where Self: Sized + Clone { Cycle { orig: self.clone(), iter: self } }
        fn partition<B: Default + Extend<Self::Item>, F: FnMut(&Self::Item) -> bool>(self, f: F) -> (B, B) where Self: Sized { let mut f = f; let mut it = self; let (mut a, mut b): (B, B) = (B::default(), B::default()); while let Some(x) = it.next() { if f(&x) { a.extend_one(x); } else { b.extend_one(x); } } (a, b) }
        #[inline] fn try_fold<B, F: FnMut(B, Self::Item) -> R, R: Try<Output = B>>(&mut self, init: B, f: F) -> R where Self: Sized { let mut f = f; let mut acc = init; while let Some(x) = self.next() { acc = match f(acc, x).branch() { ControlFlow::Continue(x) => x, ControlFlow::Break(r) => return R::from_residual(r) }; } R::from_output(acc) }
        #[inline] fn try_for_each<F: FnMut(Self::Item) -> R, R: Try<Output = ()>>(&mut self, f: F) -> R where Self: Sized { let mut f = f; while let Some(x) = self.next() { if let ControlFlow::Break(r) = f(x).branch() { return R::from_residual(r); } } R::from_output(()) }
        fn reduce<F: FnMut(Self::Item, Self::Item) -> Self::Item>(mut self, f: F) -> Option<Self::Item> where Self: Sized { let first = self.next()?; Some(self.fold(first, f)) }
        #[inline] fn find_map<B, F: FnMut(Self::Item) -> Option<B>>(&mut self, f: F) -> Option<B> where Self: Sized { let mut f = f; while let Some(x) = self.next() { if let Some(y) = f(x) { return Some(y); } } None }
        fn max_by<F: FnMut(&Self::Item, &Self::Item) -> Ordering>(self, compare: F) -> Option<Self::Item> where Self: Sized { let mut f = compare; self.reduce(|a, b| if let Ordering::Greater = f(&a, &b) { a } else { b }) }
        fn min_by<F: FnMut(&Self::Item, &Self::Item) -> Ordering>(self, compare: F) -> Option<Self::Item> where Self: Sized { let mut f = compare; self.reduce(|a, b| if let Ordering::Greater = f(&a, &b) { b } else { a }) }
        fn max_by_key<B: Ord, F: FnMut(&Self::Item) -> B>(self, f: F) -> Option<Self::Item> where Self: Sized { let mut f = f; let mut it = self; let mut r = match it.next() { Some(x) => x, None => return None }; let mut k = f(&r); while let Some(x) = it.next() { let n = f(&x); if !(n < k) { r = x; k = n; } } Some(r) }
        fn min_by_key<B: Ord, F: FnMut(&Self::Item) -> B>(self, f: F) -> Option<Self::Item> where Self: Sized { let mut f = f; let mut it = self; let mut r = match it.next() { Some(x) => x, None => return None }; let mut k = f(&r); while let Some(x) = it.next() { let n = f(&x); if n < k { r = x; k = n; } } Some(r) }
        fn unzip<A, B, FromA: Default + Extend<A>, FromB: Default + Extend<B>>(self) -> (FromA, FromB) where Self: Sized + Iterator<Item = (A, B)> { let mut r = (FromA::default(), FromB::default()); r.extend(self); r }
        fn partial_cmp<I: IntoIterator>(self, other: I) -> Option<Ordering> where Self::Item: PartialOrd<I::Item>, Self: Sized { let (mut a, mut b) = (self, other.into_iter()); loop { let x = a.next(); match (x, b.next()) { (None, None) => return Some(Ordering::Equal), (None, _) => return Some(Ordering::Less), (_, None) => return Some(Ordering::Greater), (Some(x), Some(y)) => match x.partial_cmp(&y) { Some(Ordering::Equal) => {} o => return o } } } }
        fn eq<I: IntoIterator>(self, other: I) -> bool where Self::Item: PartialEq<I::Item>, Self: Sized { let (mut a, mut b) = (self, other.into_iter()); loop { let x = a.next(); match (x, b.next()) { (None, None) => return true, (Some(x), Some(y)) => if !(x == y) { return false; }, _ => return false } } }
        #[inline] fn ne<I: IntoIterator>(self, other: I) -> bool where Self::Item: PartialEq<I::Item>, Self: Sized { !self.eq(other) }
        #[inline] fn lt<I: IntoIterator>(self, other: I) -> bool where Self::Item: PartialOrd<I::Item>, Self: Sized { matches!(self.partial_cmp(other), Some(Ordering::Less)) }
        #[inline] fn le<I: IntoIterator>(self, other: I) -> bool where Self::Item: PartialOrd<I::Item>, Self: Sized { matches!(self.partial_cmp(other), Some(Ordering::Less | Ordering::Equal)) }
        #[inline] fn gt<I: IntoIterator>(self, other: I) -> bool where Self::Item: PartialOrd<I::Item>, Self: Sized { matches!(self.partial_cmp(other), Some(Ordering::Greater)) }
        #[inline] fn ge<I: IntoIterator>(self, other: I) -> bool where Self::Item: PartialOrd<I::Item>, Self: Sized { matches!(self.partial_cmp(other), Some(Ordering::Greater | Ordering::Equal)) }
        #[inline] fn collect<B: FromIterator<Self::Item>>(self) -> B where Self: Sized { B::from_iter(self) }
    }
    #[lang = "into_iterator"] pub const trait IntoIterator { type Item; type IntoIter: Iterator<Item = Self::Item>; #[lang = "into_iter"] fn into_iter(self) -> Self::IntoIter; }
    impl<I: Iterator> IntoIterator for I { type Item = I::Item; type IntoIter = I; #[inline] fn into_iter(self) -> I { self } }
    impl<I: Iterator + ?Sized> Iterator for &mut I { type Item = I::Item; #[inline] fn next(&mut self) -> Option<I::Item> { (**self).next() } #[inline] fn size_hint(&self) -> (usize, Option<usize>) { (**self).size_hint() } #[inline] fn nth(&mut self, n: usize) -> Option<I::Item> { (**self).nth(n) } }
    impl<I: DoubleEndedIterator + ?Sized> DoubleEndedIterator for &mut I { #[inline] fn next_back(&mut self) -> Option<I::Item> { (**self).next_back() } #[inline] fn nth_back(&mut self, n: usize) -> Option<I::Item> { (**self).nth_back(n) } }
    impl<I: ExactSizeIterator + ?Sized> ExactSizeIterator for &mut I { #[inline] fn len(&self) -> usize { (**self).len() } }
    impl<I: FusedIterator + ?Sized> FusedIterator for &mut I {}
    pub const trait DoubleEndedIterator: Iterator {
        fn next_back(&mut self) -> Option<Self::Item>;
        fn nth_back(&mut self, n: usize) -> Option<Self::Item> { let mut i = 0; while i < n { if self.next_back().is_none() { return None; } i += 1; } self.next_back() }
        #[inline] fn rfold<B, F: FnMut(B, Self::Item) -> B>(self, init: B, f: F) -> B where Self: Sized { let mut f = f; let mut it = self; let mut acc = init; while let Some(x) = it.next_back() { acc = f(acc, x); } acc }
        #[inline] fn rfind<P: FnMut(&Self::Item) -> bool>(&mut self, predicate: P) -> Option<Self::Item> where Self: Sized { let mut p = predicate; while let Some(x) = self.next_back() { if p(&x) { return Some(x); } } None }
        #[inline] fn try_rfold<B, F: FnMut(B, Self::Item) -> R, R: Try<Output = B>>(&mut self, init: B, f: F) -> R where Self: Sized { let mut f = f; let mut acc = init; while let Some(x) = self.next_back() { acc = match f(acc, x).branch() { ControlFlow::Continue(x) => x, ControlFlow::Break(r) => return R::from_residual(r) }; } R::from_output(acc) }
    }
    pub trait ExactSizeIterator: Iterator { #[inline] fn len(&self) -> usize { self.size_hint().0 } }
    pub trait FromIterator<A> { fn from_iter<T: IntoIterator<Item = A>>(iter: T) -> Self; }
    /// Hands on what is in `Ok` or `Some`; at the first that is not, it stops and keeps that.
    struct Shunt<'a, I, R> { iter: I, residual: &'a mut Option<R> }
    impl<'a, T, E, I: Iterator<Item = Result<T, E>>> Iterator for Shunt<'a, I, Result<T, E>> { type Item = T; #[inline] fn next(&mut self) -> Option<T> { match self.iter.next() { Some(Ok(x)) => Some(x), Some(Err(e)) => { *self.residual = Some(Err(e)); None } None => None } } }
    impl<'a, T, I: Iterator<Item = Option<T>>> Iterator for Shunt<'a, I, Option<T>> { type Item = T; #[inline] fn next(&mut self) -> Option<T> { match self.iter.next() { Some(Some(x)) => Some(x), Some(None) => { *self.residual = Some(None); None } None => None } } }
    impl<A, E, V: FromIterator<A>> FromIterator<Result<A, E>> for Result<V, E> { fn from_iter<I: IntoIterator<Item = Result<A, E>>>(iter: I) -> Result<V, E> { let mut r: Option<Result<A, E>> = None; let v = V::from_iter(Shunt { iter: iter.into_iter(), residual: &mut r }); match r { Some(Err(e)) => Err(e), _ => Ok(v) } } }
    impl<A, V: FromIterator<A>> FromIterator<Option<A>> for Option<V> { fn from_iter<I: IntoIterator<Item = Option<A>>>(iter: I) -> Option<V> { let mut r: Option<Option<A>> = None; let v = V::from_iter(Shunt { iter: iter.into_iter(), residual: &mut r }); match r { Some(_) => None, None => Some(v) } } }
    #[derive(Clone, Debug)] pub struct Fuse<I> { iter: Option<I> }
    impl<I: Default> Default for Fuse<I> { fn default() -> Fuse<I> { Fuse { iter: Some(I::default()) } } }
    impl<I: Iterator> Iterator for Fuse<I> { type Item = I::Item;
        #[inline] fn next(&mut self) -> Option<I::Item> { match self.iter { Some(ref mut i) => match i.next() { None => { self.iter = None; None } x => x }, None => None } }
        #[inline] fn nth(&mut self, n: usize) -> Option<I::Item> { match self.iter { Some(ref mut i) => match i.nth(n) { None => { self.iter = None; None } x => x }, None => None } }
        #[inline] fn size_hint(&self) -> (usize, Option<usize>) { match self.iter { Some(ref i) => i.size_hint(), None => (0, Some(0)) } } }
    impl<I: DoubleEndedIterator> DoubleEndedIterator for Fuse<I> {
        #[inline] fn next_back(&mut self) -> Option<I::Item> { match self.iter { Some(ref mut i) => match i.next_back() { None => { self.iter = None; None } x => x }, None => None } }
        #[inline] fn nth_back(&mut self, n: usize) -> Option<I::Item> { match self.iter { Some(ref mut i) => match i.nth_back(n) { None => { self.iter = None; None } x => x }, None => None } } }
    impl<I: ExactSizeIterator> ExactSizeIterator for Fuse<I> { #[inline] fn len(&self) -> usize { match self.iter { Some(ref i) => i.len(), None => 0 } } }
    /// What is in `$x`, or that iterator is done and goes.
    macro_rules! part { ($x:expr, $next:ident) => { if let Some(ref mut a) = $x { match a.$next() { None => $x = None, x => return x } } } }
    pub struct FlatMap<I, U: IntoIterator, F> { iter: Fuse<I>, f: F, front: Option<U::IntoIter>, back: Option<U::IntoIter> }
    impl<I: Clone, U: IntoIterator<IntoIter: Clone>, F: Clone> Clone for FlatMap<I, U, F> { fn clone(&self) -> Self { FlatMap { iter: self.iter.clone(), f: self.f.clone(), front: self.front.clone(), back: self.back.clone() } } }
    impl<I: Debug, U: IntoIterator<IntoIter: Debug>, F> Debug for FlatMap<I, U, F> { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { f.debug_struct("FlatMap").field("inner", &Inner { iter: &Fuse { iter: match self.iter.iter { Some(ref iter) => Some(Map { iter, f: () }), None => None } }, frontiter: &self.front, backiter: &self.back }).finish() } }
    impl<I: Iterator, U: IntoIterator, F> Iterator for FlatMap<I, U, F> where F: FnMut(I::Item) -> U { type Item = U::Item;
        #[inline] fn next(&mut self) -> Option<U::Item> { loop { part!(self.front, next); match self.iter.next() { Some(x) => self.front = Some((self.f)(x).into_iter()), None => { part!(self.back, next); return None; } } } }
        fn size_hint(&self) -> (usize, Option<usize>) {
            let (a, x) = match self.front { Some(ref f) => f.size_hint(), None => (0, Some(0)) }; let (b, y) = match self.back { Some(ref f) => f.size_hint(), None => (0, Some(0)) };
            (a.saturating_add(b), match (self.iter.size_hint(), x, y) { ((0, Some(0)), Some(x), Some(y)) => x.checked_add(y), _ => None })
        } }
    impl<I: Iterator, U: IntoIterator, F> DoubleEndedIterator for FlatMap<I, U, F> where F: FnMut(I::Item) -> U, I: DoubleEndedIterator, U::IntoIter: DoubleEndedIterator {
        #[inline] fn next_back(&mut self) -> Option<U::Item> { loop { part!(self.back, next_back); match self.iter.next_back() { Some(x) => self.back = Some((self.f)(x).into_iter()), None => { part!(self.front, next_back); return None; } } } } }
    impl<I: Iterator, U: IntoIterator, F> FusedIterator for FlatMap<I, U, F> where F: FnMut(I::Item) -> U {}
    pub struct Flatten<I: Iterator<Item: IntoIterator>> { iter: Fuse<I>, front: Option<<I::Item as IntoIterator>::IntoIter>, back: Option<<I::Item as IntoIterator>::IntoIter> }
    impl<U: Clone, I: Clone + Iterator<Item: IntoIterator<IntoIter = U>>> Clone for Flatten<I> { fn clone(&self) -> Self { Flatten { iter: self.iter.clone(), front: self.front.clone(), back: self.back.clone() } } }
    impl<U: Debug, I: Debug + Iterator<Item: IntoIterator<IntoIter = U>>> Debug for Flatten<I> { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { f.debug_struct("Flatten").field("inner", &Inner { iter: &self.iter, frontiter: &self.front, backiter: &self.back }).finish() } }
    impl<I: Default + Iterator<Item: IntoIterator>> Default for Flatten<I> { fn default() -> Self { Flatten { iter: Fuse::default(), front: None, back: None } } }
    /// As the real one is made of these.
    struct Inner<'a, I, U> { iter: &'a Fuse<I>, frontiter: &'a Option<U>, backiter: &'a Option<U> }
    impl<I: Debug, U: Debug> Debug for Inner<'_, I, U> { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { f.debug_struct("FlattenCompat").field("iter", self.iter).field("frontiter", self.frontiter).field("backiter", self.backiter).finish() } }
    impl<U: Iterator, I: Iterator<Item: IntoIterator<IntoIter = U, Item = U::Item>>> Iterator for Flatten<I> { type Item = U::Item;
        #[inline] fn next(&mut self) -> Option<U::Item> { loop { part!(self.front, next); match self.iter.next() { Some(x) => self.front = Some(x.into_iter()), None => { part!(self.back, next); return None; } } } }
        fn size_hint(&self) -> (usize, Option<usize>) {
            let (a, x) = match self.front { Some(ref f) => f.size_hint(), None => (0, Some(0)) }; let (b, y) = match self.back { Some(ref f) => f.size_hint(), None => (0, Some(0)) };
            (a.saturating_add(b), match (self.iter.size_hint(), x, y) { ((0, Some(0)), Some(x), Some(y)) => x.checked_add(y), _ => None })
        } }
    impl<U: Iterator, I: Iterator<Item: IntoIterator<IntoIter = U, Item = U::Item>>> DoubleEndedIterator for Flatten<I> where I: DoubleEndedIterator, U: DoubleEndedIterator {
        #[inline] fn next_back(&mut self) -> Option<U::Item> { loop { part!(self.back, next_back); match self.iter.next_back() { Some(x) => self.back = Some(x.into_iter()), None => { part!(self.front, next_back); return None; } } } } }
    impl<U: Iterator, I: Iterator<Item: IntoIterator<IntoIter = U, Item = U::Item>>> FusedIterator for Flatten<I> {}
    #[derive(Clone, Debug)] pub struct Cycle<I> { orig: I, iter: I }
    impl<I: Clone + Iterator> Iterator for Cycle<I> { type Item = I::Item;
        #[inline] fn next(&mut self) -> Option<I::Item> { match self.iter.next() { None => { self.iter = self.orig.clone(); self.iter.next() } x => x } }
        #[inline] fn size_hint(&self) -> (usize, Option<usize>) { match self.orig.size_hint() { (0, Some(0)) => (0, Some(0)), (0, _) => (0, None), _ => (usize::MAX, None) } } }
    impl<I: Clone + Iterator> FusedIterator for Cycle<I> {}
    #[derive(Clone)] pub struct SkipWhile<I, P> { iter: I, flag: bool, predicate: P }
    impl<I: Iterator, P: FnMut(&I::Item) -> bool> Iterator for SkipWhile<I, P> { type Item = I::Item;
        #[inline] fn next(&mut self) -> Option<I::Item> { loop { let x = self.iter.next(); if self.flag { return x; } match x { Some(x) => if !(self.predicate)(&x) { self.flag = true; return Some(x); }, None => return None } } }
        #[inline] fn size_hint(&self) -> (usize, Option<usize>) { (0, self.iter.size_hint().1) } }
    #[derive(Clone)] pub struct MapWhile<I, P> { iter: I, predicate: P }
    impl<B, I: Iterator, P: FnMut(I::Item) -> Option<B>> Iterator for MapWhile<I, P> { type Item = B; #[inline] fn next(&mut self) -> Option<B> { match self.iter.next() { Some(x) => (self.predicate)(x), None => None } } #[inline] fn size_hint(&self) -> (usize, Option<usize>) { (0, self.iter.size_hint().1) } }
    #[derive(Clone)] pub struct Scan<I, St, F> { iter: I, f: F, state: St }
    impl<B, I: Iterator, St, F: FnMut(&mut St, I::Item) -> Option<B>> Iterator for Scan<I, St, F> { type Item = B; #[inline] fn next(&mut self) -> Option<B> { match self.iter.next() { Some(x) => (self.f)(&mut self.state, x), None => None } } #[inline] fn size_hint(&self) -> (usize, Option<usize>) { (0, self.iter.size_hint().1) } }
    #[derive(Clone)] pub struct Inspect<I, F> { iter: I, f: F }
    impl<I: Iterator, F: FnMut(&I::Item)> Iterator for Inspect<I, F> { type Item = I::Item; #[inline] fn next(&mut self) -> Option<I::Item> { let x = self.iter.next(); if let Some(ref y) = x { (self.f)(y); } x } #[inline] fn size_hint(&self) -> (usize, Option<usize>) { self.iter.size_hint() } }
    impl<I: DoubleEndedIterator, F: FnMut(&I::Item)> DoubleEndedIterator for Inspect<I, F> { #[inline] fn next_back(&mut self) -> Option<I::Item> { let x = self.iter.next_back(); if let Some(ref y) = x { (self.f)(y); } x } }
    impl<I: ExactSizeIterator, F: FnMut(&I::Item)> ExactSizeIterator for Inspect<I, F> { #[inline] fn len(&self) -> usize { self.iter.len() } }
    impl<I: Debug, P> Debug for SkipWhile<I, P> { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { f.debug_struct("SkipWhile").field("iter", &self.iter).field("flag", &self.flag).finish() } }
    impl<I: Debug, St: Debug, F> Debug for Scan<I, St, F> { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { f.debug_struct("Scan").field("iter", &self.iter).field("state", &self.state).finish() } }
    macro_rules! fused { ($([$($g:tt)*] $t:ty;)*) => { $( impl<$($g)*> FusedIterator for $t {} )* } }
    fused! {
        [B, I: FusedIterator, F: FnMut(I::Item) -> B] Map<I, F>; [I: FusedIterator, P: FnMut(&I::Item) -> bool] Filter<I, P>; [B, I: FusedIterator, F: FnMut(I::Item) -> Option<B>] FilterMap<I, F>; [I: FusedIterator, F: FnMut(&I::Item)] Inspect<I, F>;
        [I: FusedIterator, P: FnMut(&I::Item) -> bool] SkipWhile<I, P>; [I: FusedIterator, P: FnMut(&I::Item) -> bool] TakeWhile<I, P>; [I: FusedIterator] Enumerate<I>; [I: FusedIterator] Take<I>; [I: FusedIterator] Skip<I>; [I: FusedIterator] StepBy<I>; [I: FusedIterator] Peekable<I>;
        [I: FusedIterator + DoubleEndedIterator] Rev<I>; [A: FusedIterator, B: FusedIterator] Zip<A, B>; [A: FusedIterator, B: FusedIterator<Item = A::Item>] Chain<A, B>; ['a, I: FusedIterator<Item = &'a T>, T: 'a + Copy] Copied<I>; ['a, I: FusedIterator<Item = &'a T>, T: 'a + Clone] Cloned<I>;
        [I: Iterator] Fuse<I>; [A: Step] super::ops::Range<A>; [A: Step] super::ops::RangeFrom<A>; [A: Step] super::ops::RangeInclusive<A>; ['a, T] super::slice::Iter<'a, T>; ['a, T] super::slice::IterMut<'a, T>;
    }
    impl<I: Default> Default for Enumerate<I> { fn default() -> Self { Enumerate { iter: I::default(), count: 0 } } }
    impl<A: Default, B: Default> Default for Chain<A, B> { fn default() -> Self { Chain { a: Some(A::default()), b: Some(B::default()) } } }
    impl<I: Default> Default for Cloned<I> { fn default() -> Self { Cloned { it: I::default() } } }
    impl<I: Default> Default for Copied<I> { fn default() -> Self { Copied { it: I::default() } } }
    impl<I: Default> Default for Rev<I> { fn default() -> Self { Rev { iter: I::default() } } }
    pub trait Extend<A> { fn extend<T: IntoIterator<Item = A>>(&mut self, iter: T); /* unstable */ fn extend_one(&mut self, item: A) { self.extend(Some(item)); } fn extend_reserve(&mut self, additional: usize) { let _ = additional; } unsafe fn extend_one_unchecked(&mut self, item: A) where Self: Sized { self.extend_one(item); } }
    impl Extend<()> for () { fn extend<T: IntoIterator<Item = ()>>(&mut self, iter: T) { iter.into_iter().for_each(drop) } }
    impl FromIterator<()> for () { fn from_iter<I: IntoIterator<Item = ()>>(iter: I) { iter.into_iter().for_each(|()| {}) } }
    macro_rules! tuples { ($([$($T:ident $E:ident $n:tt)*])*) => { $(
        impl<$($T,)* $($E: Extend<$T>),*> Extend<($($T,)*)> for ($($E,)*) { fn extend<I: IntoIterator<Item = ($($T,)*)>>(&mut self, iter: I) { let mut it = iter.into_iter(); while let Some(x) = it.next() { $( self.$n.extend_one(x.$n); )* } } }
        impl<$($T,)* $($E: Default + Extend<$T>),*> FromIterator<($($T,)*)> for ($($E,)*) { fn from_iter<I: IntoIterator<Item = ($($T,)*)>>(iter: I) -> Self { let mut r = <($($E,)*)>::default(); r.extend(iter); r } }
    )* } }
    tuples! { [A EA 0] [A EA 0 B EB 1] [A EA 0 B EB 1 C EC 2] [A EA 0 B EB 1 C EC 2 D ED 3] [A EA 0 B EB 1 C EC 2 D ED 3 E EE 4] [A EA 0 B EB 1 C EC 2 D ED 3 E EE 4 F EF 5] }
    /// Its `size_hint` is exact, or there are more than `usize::MAX`.
    #[unsafe(rustc_allow_lifetime_dependent_specialization)] pub unsafe trait TrustedLen: Iterator {}
    unsafe impl<I: TrustedLen + ?Sized> TrustedLen for &mut I {}
    unsafe impl<A: TrustedStep> TrustedLen for super::ops::Range<A> {} unsafe impl<A: TrustedStep> TrustedLen for super::ops::RangeInclusive<A> {} unsafe impl<A: TrustedStep> TrustedLen for super::ops::RangeFrom<A> {}
    unsafe impl<'a, T> TrustedLen for super::slice::Iter<'a, T> {} unsafe impl<'a, T> TrustedLen for super::slice::IterMut<'a, T> {} unsafe impl<T, const N: usize> TrustedLen for super::array::IntoIter<T, N> {}
    unsafe impl<B, I: TrustedLen, F: FnMut(I::Item) -> B> TrustedLen for Map<I, F> {} unsafe impl<I: TrustedLen> TrustedLen for Enumerate<I> {} unsafe impl<A: TrustedLen, B: TrustedLen> TrustedLen for Zip<A, B> {}
    unsafe impl<A: TrustedLen, B: TrustedLen<Item = A::Item>> TrustedLen for Chain<A, B> {} unsafe impl<I: TrustedLen + DoubleEndedIterator> TrustedLen for Rev<I> {} unsafe impl<I: TrustedLen> TrustedLen for Take<I> {} unsafe impl<I: TrustedLen> TrustedLen for Peekable<I> {}
    unsafe impl<'a, I: TrustedLen<Item = &'a T>, T: Copy> TrustedLen for Copied<I> {} unsafe impl<'a, I: TrustedLen<Item = &'a T>, T: Clone> TrustedLen for Cloned<I> {} unsafe impl<A, F: FnMut() -> A> TrustedLen for RepeatWith<F> {}
    pub trait Sum<A = Self> { fn sum<I: Iterator<Item = A>>(iter: I) -> Self; }
    pub trait Product<A = Self> { fn product<I: Iterator<Item = A>>(iter: I) -> Self; }
    macro_rules! wrapped { ($($tr:ident $f:ident)*) => { $(
        impl<T, U: $tr<T>> $tr<Option<T>> for Option<U> { fn $f<I: Iterator<Item = Option<T>>>(iter: I) -> Option<U> { let mut r: Option<Option<T>> = None; let v = U::$f(Shunt { iter, residual: &mut r }); match r { Some(_) => None, None => Some(v) } } }
        impl<T, E, U: $tr<T>> $tr<Result<T, E>> for Result<U, E> { fn $f<I: Iterator<Item = Result<T, E>>>(iter: I) -> Result<U, E> { let mut r: Option<Result<T, E>> = None; let v = U::$f(Shunt { iter, residual: &mut r }); match r { Some(Err(e)) => Err(e), _ => Ok(v) } } }
    )* } }
    wrapped! { Sum sum Product product }
    macro_rules! ints { ($($t:ty)*) => { $(
        impl Product for $t { #[inline] #[rustc_inherit_overflow_checks] fn product<I: Iterator<Item = $t>>(iter: I) -> $t { let mut it = iter; let mut n = 1; while let Some(x) = it.next() { n *= x; } n } }
        impl<'a> Product<&'a $t> for $t { #[inline] #[rustc_inherit_overflow_checks] fn product<I: Iterator<Item = &'a $t>>(iter: I) -> $t { let mut it = iter; let mut n = 1; while let Some(x) = it.next() { n *= *x; } n } }
        impl Sum for $t { #[inline] #[rustc_inherit_overflow_checks] fn sum<I: Iterator<Item = $t>>(iter: I) -> $t { let mut it = iter; let mut n = 0; while let Some(x) = it.next() { n += x; } n } }
        impl<'a> Sum<&'a $t> for $t { #[inline] #[rustc_inherit_overflow_checks] fn sum<I: Iterator<Item = &'a $t>>(iter: I) -> $t { let mut it = iter; let mut n = 0; while let Some(x) = it.next() { n += *x; } n } }
        unsafe impl TrustedStep for $t {} impl Step for $t { #[inline] fn up(self) -> $t { self.wrapping_add(1) } #[inline] fn down(self) -> $t { self.wrapping_sub(1) }
            #[inline] fn gap(self, end: $t) -> Option<usize> { let d = end.abs_diff(self); if super::mem::size_of::<$t>() <= super::mem::size_of::<usize>() || d as u128 <= usize::MAX as u128 { Some(d as usize) } else { None } }
            #[inline] #[rustc_inherit_overflow_checks] fn forward(self, n: usize) -> $t { if self.forward_checked(n).is_none() { let _ = <$t>::MAX + 1; } self.on(n) }
            #[inline] fn on(self, n: usize) -> $t { self.wrapping_add(n as $t) } }
    )* } }
    macro_rules! floats { ($($t:ty)*) => { $(
        impl Product for $t { #[inline] fn product<I: Iterator<Item = $t>>(iter: I) -> $t { let mut it = iter; let mut n = 1.0; while let Some(x) = it.next() { n *= x; } n } }
        impl<'a> Product<&'a $t> for $t { #[inline] fn product<I: Iterator<Item = &'a $t>>(iter: I) -> $t { let mut it = iter; let mut n = 1.0; while let Some(x) = it.next() { n *= *x; } n } }
        impl Sum for $t { #[inline] fn sum<I: Iterator<Item = $t>>(iter: I) -> $t { let mut it = iter; let mut n = -0.0; while let Some(x) = it.next() { n += x; } n } }
        impl<'a> Sum<&'a $t> for $t { #[inline] fn sum<I: Iterator<Item = &'a $t>>(iter: I) -> $t { let mut it = iter; let mut n = -0.0; while let Some(x) = it.next() { n += *x; } n } }
    )* } }
    floats! { f32 f64 }
    /// Its steps are what they should be, as those of numbers.
    #[rustc_specialization_trait] pub unsafe trait TrustedStep: Step {}
    pub trait Step: Copy + PartialOrd { fn up(self) -> Self; fn down(self) -> Self; /* how many up to `end`, which is not less; none if too many */ fn gap(self, end: Self) -> Option<usize>; /* so many up */ fn on(self, n: usize) -> Self;
        // As in the real one, for what is taken from there.
        #[inline] fn before(self) -> Option<Self> { let x = self.down(); if x < self { Some(x) } else { None } }
        #[inline] fn forward_checked(self, n: usize) -> Option<Self> { let x = self.on(n); if x >= self && self.gap(x) == Some(n) { Some(x) } else { None } }
        #[inline] fn forward(self, n: usize) -> Self { self.forward_checked(n).expect("overflow in `Step::forward`") } }
    // Without the surrogates.
    unsafe impl TrustedStep for char {} impl Step for char {
        #[inline] fn up(self) -> char { unsafe { super::char::from_u32_unchecked(match self { '\u{d7ff}' => 0xe000, '\u{10ffff}' => 0x10ffff, _ => self as u32 + 1 }) } }
        #[inline] fn down(self) -> char { unsafe { super::char::from_u32_unchecked(match self { '\u{e000}' => 0xd7ff, '\0' => 0, _ => self as u32 - 1 }) } }
        #[inline] fn gap(self, end: char) -> Option<usize> { Some((end as u32 - self as u32 - if self < '\u{e000}' && end >= '\u{e000}' { 0x800 } else { 0 }) as usize) }
        #[inline] fn before(self) -> Option<char> { if self == '\0' { None } else { Some(self.down()) } }
        #[inline] fn forward_checked(self, n: usize) -> Option<char> { match self.gap(char::MAX) { Some(m) if n <= m => Some(self.on(n)), _ => None } }
        #[inline] fn on(self, n: usize) -> char { let x = self as u32 + n as u32; unsafe { super::char::from_u32_unchecked(if self < '\u{e000}' && x >= 0xd800 { x + 0x800 } else { x }) } }
    }
    ints! { i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize }
    impl<A: Step> Iterator for super::ops::Range<A> { type Item = A; 
        #[inline] fn size_hint(&self) -> (usize, Option<usize>) { if self.start < self.end { let n = self.start.gap(self.end); (n.unwrap_or(usize::MAX), n) } else { (0, Some(0)) } }
        #[inline] fn nth(&mut self, n: usize) -> Option<A> { if self.start < self.end { if n < self.start.gap(self.end).unwrap_or(usize::MAX) { let x = self.start.on(n); self.start = x.up(); return Some(x); } self.start = self.end; } None }
        #[inline] fn next(&mut self) -> Option<A> { let x = self.start; if x < self.end { self.start = x.up(); Some(x) } else { None } } }
    macro_rules! exact { ($($t:ident)*) => { $( impl ExactSizeIterator for super::ops::Range<$t> {} )* } }
    exact! { usize u8 isize i8 u16 i16 u32 i32 }
    impl<A: Step> DoubleEndedIterator for super::ops::Range<A> { #[inline] fn next_back(&mut self) -> Option<A> { if self.start < self.end { self.end = self.end.down(); Some(self.end) } else { None } } }
    impl<A: Step> Iterator for super::ops::RangeFrom<A> { type Item = A; #[inline] fn size_hint(&self) -> (usize, Option<usize>) { (usize::MAX, None) } #[inline] fn nth(&mut self, n: usize) -> Option<A> { let x = self.start.forward(n); self.start = x.forward(1); Some(x) } #[inline] fn next(&mut self) -> Option<A> { let x = self.start; self.start = x.up(); if !(x < self.start) { x.forward(1); } Some(x) } }
    impl<A: Step> Iterator for super::ops::RangeInclusive<A> { type Item = A; 
        #[inline] fn size_hint(&self) -> (usize, Option<usize>) { if self.exhausted || !(self.start <= self.end) { return (0, Some(0)); } match self.start.gap(self.end) { Some(n) => (n.saturating_add(1), n.checked_add(1)), None => (usize::MAX, None) } }
        #[inline] fn nth(&mut self, n: usize) -> Option<A> { if self.exhausted || !(self.start <= self.end) { return None; } let x = self.start.forward_checked(n); self.goes_on(if let Some(x) = x { x.forward_checked(1) } else { None }); match x { Some(y) if y <= self.end => x, _ => None } }
        #[inline] fn next(&mut self) -> Option<A> { if self.exhausted { return None; } let x = self.start; if x < self.end { self.start = x.up(); Some(x) } else if x == self.end { self.goes_on(x.forward_checked(1)); Some(x) } else { None } } }
    // What is left of it when it has ended can be seen.
    impl<A: Step> super::ops::RangeInclusive<A> { fn goes_on(&mut self, start: Option<A>) { if let Some(x) = start { self.start = x; } else { self.exhausted = true; } } fn ends(&mut self, x: A) { if let Some(x) = x.before() { self.end = x; } else { self.exhausted = true; } } }
    impl<A: Step> DoubleEndedIterator for super::ops::RangeInclusive<A> { #[inline] fn next_back(&mut self) -> Option<A> { if self.exhausted { return None; } let x = self.end; if self.start < x { self.end = x.down(); Some(x) } else if x == self.start { self.ends(x); Some(x) } else { None } } }
    macro_rules! by_iter { ($($T:ident $n:literal)*) => { $( impl<I: Debug, F> Debug for $T<I, F> { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { f.debug_struct($n).field("iter", &self.iter).finish() } } )* } }
    by_iter! { Map "Map" Filter "Filter" FilterMap "FilterMap" MapWhile "MapWhile" Inspect "Inspect" }
    impl<A: Debug, B: Debug> Debug for Zip<A, B> { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { f.debug_struct("Zip").field("a", &self.a).field("b", &self.b).finish() } }
    impl<I: Debug, P> Debug for TakeWhile<I, P> { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { f.debug_struct("TakeWhile").field("iter", &self.iter).field("flag", &self.done).finish() } }
    impl<I: Iterator + Debug> Debug for Peekable<I> where I::Item: Debug { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { f.debug_struct("Peekable").field("iter", &self.iter).field("peeked", &self.peeked).finish() } }
    #[derive(Clone)] pub struct Map<I, F> { pub(crate) iter: I, f: F }
    impl<B, I: Iterator, F: FnMut(I::Item) -> B> Iterator for Map<I, F> { type Item = B; #[inline] fn next(&mut self) -> Option<B> { match self.iter.next() { Some(x) => Some((self.f)(x)), None => None } } #[inline] fn size_hint(&self) -> (usize, Option<usize>) { self.iter.size_hint() } }
    impl<B, I: ExactSizeIterator, F: FnMut(I::Item) -> B> ExactSizeIterator for Map<I, F> { #[inline] fn len(&self) -> usize { self.iter.len() } }
    impl<B, I: DoubleEndedIterator, F: FnMut(I::Item) -> B> DoubleEndedIterator for Map<I, F> { #[inline] fn next_back(&mut self) -> Option<B> { match self.iter.next_back() { Some(x) => Some((self.f)(x)), None => None } } }
    #[derive(Clone)] pub struct Filter<I, P> { pub(crate) iter: I, predicate: P }
    impl<I: Iterator, P: FnMut(&I::Item) -> bool> Iterator for Filter<I, P> { type Item = I::Item; #[inline] fn next(&mut self) -> Option<I::Item> { while let Some(x) = self.iter.next() { if (self.predicate)(&x) { return Some(x); } } None } #[inline] fn size_hint(&self) -> (usize, Option<usize>) { (0, self.iter.size_hint().1) } #[inline] #[rustc_inherit_overflow_checks] fn count(self) -> usize { let most = self.iter.size_hint().1.unwrap_or(usize::MAX); let (mut it, mut p, mut n) = (self.iter, self.predicate, 0); while let Some(x) = it.next() { n += p(&x) as usize; } let _ = most - n; n } }
    impl<I: DoubleEndedIterator, P: FnMut(&I::Item) -> bool> DoubleEndedIterator for Filter<I, P> { #[inline] fn next_back(&mut self) -> Option<I::Item> { while let Some(x) = self.iter.next_back() { if (self.predicate)(&x) { return Some(x); } } None } }
    #[derive(Clone)] pub struct FilterMap<I, F> { iter: I, f: F }
    impl<B, I: Iterator, F: FnMut(I::Item) -> Option<B>> Iterator for FilterMap<I, F> { type Item = B; #[inline] fn next(&mut self) -> Option<B> { while let Some(x) = self.iter.next() { if let Some(y) = (self.f)(x) { return Some(y); } } None } #[inline] fn size_hint(&self) -> (usize, Option<usize>) { (0, self.iter.size_hint().1) } }
    impl<B, I: DoubleEndedIterator, F: FnMut(I::Item) -> Option<B>> DoubleEndedIterator for FilterMap<I, F> { #[inline] fn next_back(&mut self) -> Option<B> { while let Some(x) = self.iter.next_back() { if let Some(y) = (self.f)(x) { return Some(y); } } None } }
    #[derive(Clone, Debug)] pub struct Enumerate<I> { iter: I, count: usize }
    impl<I: Iterator> Iterator for Enumerate<I> { type Item = (usize, I::Item); #[inline] #[rustc_inherit_overflow_checks] fn next(&mut self) -> Option<(usize, I::Item)> { match self.iter.next() { Some(x) => { let i = self.count; self.count += 1; Some((i, x)) } None => None } } #[inline] fn size_hint(&self) -> (usize, Option<usize>) { self.iter.size_hint() } }
    impl<I: ExactSizeIterator + DoubleEndedIterator> DoubleEndedIterator for Enumerate<I> { #[inline] fn next_back(&mut self) -> Option<(usize, I::Item)> { match self.iter.next_back() { Some(x) => Some((self.count + self.iter.len(), x)), None => None } } }
    impl<I: ExactSizeIterator> ExactSizeIterator for Enumerate<I> { #[inline] fn len(&self) -> usize { self.iter.len() } }
    #[derive(Clone)] pub struct Zip<A, B> { a: A, b: B }
    impl<A: Iterator, B: Iterator> Iterator for Zip<A, B> { type Item = (A::Item, B::Item); #[inline] fn next(&mut self) -> Option<(A::Item, B::Item)> { let x = match self.a.next() { Some(x) => x, None => return None }; match self.b.next() { Some(y) => Some((x, y)), None => None } } #[inline] fn size_hint(&self) -> (usize, Option<usize>) { let ((a, x), (b, y)) = (self.a.size_hint(), self.b.size_hint()); (if a < b { a } else { b }, match (x, y) { (Some(x), Some(y)) => Some(if x < y { x } else { y }), (x, None) => x, (None, y) => y }) } }
    impl<A: ExactSizeIterator + DoubleEndedIterator, B: ExactSizeIterator + DoubleEndedIterator> DoubleEndedIterator for Zip<A, B> { fn next_back(&mut self) -> Option<(A::Item, B::Item)> {
        let (a, b) = (self.a.len(), self.b.len()); if a > b { self.a.nth_back(a - b - 1); } else if b > a { self.b.nth_back(b - a - 1); }
        match (self.a.next_back(), self.b.next_back()) { (Some(x), Some(y)) => Some((x, y)), _ => None } } }
    #[derive(Clone, Debug)] pub struct StepBy<I> { iter: I, step_minus_one: usize, first_take: bool }
    impl<I: Iterator> Iterator for StepBy<I> { type Item = I::Item;
        #[inline] fn next(&mut self) -> Option<I::Item> { let n = if self.first_take { 0 } else { self.step_minus_one }; self.first_take = false; self.iter.nth(n) }
        fn size_hint(&self) -> (usize, Option<usize>) {
            let (lo, hi) = self.iter.size_hint();
            let f = |n: usize| if self.first_take { if n == 0 { 0 } else { 1 + (n - 1) / (self.step_minus_one + 1) } } else { n / (self.step_minus_one + 1) };
            (f(lo), match hi { Some(n) => Some(f(n)), None => None })
        }
    }
    impl<I: DoubleEndedIterator + ExactSizeIterator> DoubleEndedIterator for StepBy<I> {
        fn next_back(&mut self) -> Option<I::Item> { let r = self.iter.len() % (self.step_minus_one + 1); let n = if !self.first_take { r } else if r == 0 { self.step_minus_one } else { r - 1 }; self.iter.nth_back(n) }
    }
    impl<I: ExactSizeIterator> ExactSizeIterator for StepBy<I> {}
    #[inline] pub fn zip<A: IntoIterator, B: IntoIterator>(a: A, b: B) -> Zip<A::IntoIter, B::IntoIter> { a.into_iter().zip(b) }
    #[inline] pub fn chain<A: IntoIterator, B: IntoIterator<Item = A::Item>>(a: A, b: B) -> Chain<A::IntoIter, B::IntoIter> { a.into_iter().chain(b) }
    impl<A: ExactSizeIterator, B: ExactSizeIterator> ExactSizeIterator for Zip<A, B> {}
    #[derive(Clone, Debug)] pub struct Chain<A, B> { a: Option<A>, b: Option<B> }
    impl<A: Iterator, B: Iterator<Item = A::Item>> Iterator for Chain<A, B> { type Item = A::Item; #[inline] fn next(&mut self) -> Option<A::Item> { if let Some(ref mut a) = self.a { if let Some(x) = a.next() { return Some(x); } } self.a = None; match self.b { Some(ref mut b) => b.next(), None => None } } #[inline] fn size_hint(&self) -> (usize, Option<usize>) { match (&self.a, &self.b) { (Some(a), Some(b)) => { let ((a, x), (b, y)) = (a.size_hint(), b.size_hint()); (a.saturating_add(b), match (x, y) { (Some(x), Some(y)) => x.checked_add(y), _ => None }) } (Some(a), None) => a.size_hint(), (None, Some(b)) => b.size_hint(), _ => (0, Some(0)) } } }
    impl<A: DoubleEndedIterator, B: DoubleEndedIterator<Item = A::Item>> DoubleEndedIterator for Chain<A, B> { #[inline] fn next_back(&mut self) -> Option<A::Item> { if let Some(ref mut b) = self.b { if let Some(x) = b.next_back() { return Some(x); } } self.b = None; match self.a { Some(ref mut a) => a.next_back(), None => None } } }
    #[derive(Clone, Debug)] pub struct Rev<I> { iter: I }
    impl<I> Rev<I> { pub(crate) fn into_inner(self) -> I { self.iter } }
    impl<I: DoubleEndedIterator> Iterator for Rev<I> { type Item = I::Item; #[inline] fn next(&mut self) -> Option<I::Item> { self.iter.next_back() } #[inline] fn size_hint(&self) -> (usize, Option<usize>) { self.iter.size_hint() } }
    impl<I: DoubleEndedIterator> DoubleEndedIterator for Rev<I> { #[inline] fn next_back(&mut self) -> Option<I::Item> { self.iter.next() } }
    impl<I: ExactSizeIterator + DoubleEndedIterator> ExactSizeIterator for Rev<I> { #[inline] fn len(&self) -> usize { self.iter.len() } }
    #[derive(Clone, Debug)] pub struct Take<I> { iter: I, n: usize }
    impl<I: Iterator> Iterator for Take<I> { type Item = I::Item; #[inline] fn next(&mut self) -> Option<I::Item> { if self.n != 0 { self.n -= 1; self.iter.next() } else { None } } #[inline] fn size_hint(&self) -> (usize, Option<usize>) { if self.n == 0 { return (0, Some(0)); } let (a, x) = self.iter.size_hint(); (if a < self.n { a } else { self.n }, match x { Some(x) if x < self.n => Some(x), _ => Some(self.n) }) } }
    impl<I: ExactSizeIterator + DoubleEndedIterator> DoubleEndedIterator for Take<I> { fn next_back(&mut self) -> Option<I::Item> { if self.n == 0 { return None; } let n = self.n; self.n -= 1; self.iter.nth_back(self.iter.len().saturating_sub(n)) } }
    impl<I: ExactSizeIterator> ExactSizeIterator for Take<I> {}
    #[derive(Clone, Debug)] pub struct Skip<I> { iter: I, n: usize }
    impl<I: Iterator> Iterator for Skip<I> { type Item = I::Item; #[inline] fn next(&mut self) -> Option<I::Item> { while self.n > 0 { self.n -= 1; if self.iter.next().is_none() { return None; } } self.iter.next() } fn nth(&mut self, n: usize) -> Option<I::Item> { let k = super::mem::replace(&mut self.n, 0); if k == 0 { return self.iter.nth(n); } match k.checked_add(n) { Some(n) => self.iter.nth(n), None => { self.iter.nth(k - 1)?; self.iter.nth(n) } } } #[inline] fn size_hint(&self) -> (usize, Option<usize>) { let (a, x) = self.iter.size_hint(); (a.saturating_sub(self.n), match x { Some(x) => Some(x.saturating_sub(self.n)), None => None }) } }
    impl<I: ExactSizeIterator + DoubleEndedIterator> DoubleEndedIterator for Skip<I> { #[inline] fn next_back(&mut self) -> Option<I::Item> { if self.len() > 0 { self.iter.next_back() } else { None } } }
    impl<I: ExactSizeIterator> ExactSizeIterator for Skip<I> {}
    #[derive(Clone)] pub struct TakeWhile<I, P> { iter: I, done: bool, predicate: P }
    impl<I: Iterator, P: FnMut(&I::Item) -> bool> Iterator for TakeWhile<I, P> { type Item = I::Item; #[inline] fn next(&mut self) -> Option<I::Item> { if self.done { return None; } match self.iter.next() { Some(x) => if (self.predicate)(&x) { Some(x) } else { self.done = true; None }, None => None } } #[inline] fn size_hint(&self) -> (usize, Option<usize>) { (0, if self.done { Some(0) } else { self.iter.size_hint().1 }) } }
    #[derive(Clone)] pub struct Peekable<I: Iterator> { iter: I, peeked: Option<Option<I::Item>> }
    impl<I: Iterator> Peekable<I> {
        #[inline] pub fn peek(&mut self) -> Option<&I::Item> { if self.peeked.is_none() { self.peeked = Some(self.iter.next()); } match self.peeked { Some(ref x) => x.as_ref(), None => None } }
        #[inline] pub fn peek_mut(&mut self) -> Option<&mut I::Item> { if self.peeked.is_none() { self.peeked = Some(self.iter.next()); } match self.peeked { Some(ref mut x) => x.as_mut(), None => None } }
        pub fn next_if(&mut self, func: impl FnOnce(&I::Item) -> bool) -> Option<I::Item> { match self.next() { Some(x) if func(&x) => Some(x), x => { self.peeked = Some(x); None } } }
        pub fn next_if_eq<T: ?Sized>(&mut self, expected: &T) -> Option<I::Item> where I::Item: PartialEq<T> { self.next_if(|x| x == expected) }
        pub fn next_if_map<R>(&mut self, f: impl FnOnce(I::Item) -> Result<R, I::Item>) -> Option<R> { let x = match self.next() { Some(x) => match f(x) { Ok(r) => return Some(r), Err(x) => Some(x) }, None => None }; self.peeked = Some(x); None }
        pub fn next_if_map_mut<R>(&mut self, f: impl FnOnce(&mut I::Item) -> Option<R>) -> Option<R> { let x = match self.next() { Some(mut x) => match f(&mut x) { Some(r) => return Some(r), None => Some(x) }, None => None }; self.peeked = Some(x); None }
    }
    impl<I: Iterator> Iterator for Peekable<I> { type Item = I::Item; #[inline] fn next(&mut self) -> Option<I::Item> { match self.peeked.take() { Some(x) => x, None => self.iter.next() } } #[inline] fn size_hint(&self) -> (usize, Option<usize>) { let n = match self.peeked { Some(None) => return (0, Some(0)), Some(Some(_)) => 1, None => 0 }; let (a, x) = self.iter.size_hint(); (a.saturating_add(n), match x { Some(x) => x.checked_add(n), None => None }) } }
    impl<I: DoubleEndedIterator> DoubleEndedIterator for Peekable<I> { fn next_back(&mut self) -> Option<I::Item> { match self.peeked { Some(None) => None, Some(Some(_)) => match self.iter.next_back() { None => match self.peeked.take() { Some(x) => x, None => None }, x => x }, None => self.iter.next_back() } } }
    impl<I: ExactSizeIterator> ExactSizeIterator for Peekable<I> {}
    #[derive(Clone, Debug)] pub struct Copied<I> { it: I }
    impl<I> Copied<I> { pub(crate) fn into_inner(self) -> I { self.it } }
    impl<'a, I: Iterator<Item = &'a T>, T: Copy> Iterator for Copied<I> { type Item = T; #[inline] fn next(&mut self) -> Option<T> { match self.it.next() { Some(x) => Some(*x), None => None } } #[inline] fn size_hint(&self) -> (usize, Option<usize>) { self.it.size_hint() } }
    impl<'a, I: DoubleEndedIterator<Item = &'a T>, T: Copy> DoubleEndedIterator for Copied<I> { #[inline] fn next_back(&mut self) -> Option<T> { match self.it.next_back() { Some(x) => Some(*x), None => None } } }
    impl<'a, I: ExactSizeIterator<Item = &'a T>, T: Copy> ExactSizeIterator for Copied<I> { #[inline] fn len(&self) -> usize { self.it.len() } }
    #[derive(Clone, Debug)] pub struct Cloned<I> { it: I }
    impl<'a, I: Iterator<Item = &'a T>, T: Clone> Iterator for Cloned<I> { type Item = T; #[inline] fn next(&mut self) -> Option<T> { match self.it.next() { Some(x) => Some(x.clone()), None => None } } #[inline] fn size_hint(&self) -> (usize, Option<usize>) { self.it.size_hint() } }
    impl<'a, I: DoubleEndedIterator<Item = &'a T>, T: Clone> DoubleEndedIterator for Cloned<I> { #[inline] fn next_back(&mut self) -> Option<T> { match self.it.next_back() { Some(x) => Some(x.clone()), None => None } } }
    impl<'a, I: ExactSizeIterator<Item = &'a T>, T: Clone> ExactSizeIterator for Cloned<I> { #[inline] fn len(&self) -> usize { self.it.len() } }
}
pub mod array {
    use super::{cmp::Ordering::{self, *}, fmt::Debug, hash::{Hash, Hasher}, mem::ManuallyDrop, slice::{Iter, IterMut}};
    macro_rules! eq { ($($b:ty, $a:ty;)*) => { $( impl<T: PartialEq<U>, U, const N: usize> PartialEq<$b> for $a { #[inline] fn eq(&self, o: &$b) -> bool { let a: &[T] = &self[..]; let b: &[U] = &o[..]; *a == *b } } )* } }
    eq! { [U; N], [T; N]; [U], [T; N]; [U; N], [T]; &[U], [T; N]; [U; N], &[T]; &mut [U], [T; N]; [U; N], &mut [T]; }
    #[inline] pub fn repeat<T: Clone, const N: usize>(val: T) -> [T; N] { let mut iter = super::iter::repeat_n(val, N); from_fn(move |_| unsafe { iter.next().unwrap_unchecked() }) }
    #[inline] pub const fn from_ref<T>(s: &T) -> &[T; 1] { unsafe { &*(s as *const T as *const [T; 1]) } }
    #[inline] pub const fn from_mut<T>(s: &mut T) -> &mut [T; 1] { unsafe { &mut *(s as *mut T as *mut [T; 1]) } }
    impl<T: Eq, const N: usize> Eq for [T; N] {}
    impl<T: PartialOrd, const N: usize> PartialOrd for [T; N] { #[inline] fn partial_cmp(&self, o: &[T; N]) -> Option<Ordering> { let a: &[T] = self; let b: &[T] = o; a.partial_cmp(b) } }
    impl<T: Ord, const N: usize> Ord for [T; N] { #[inline] fn cmp(&self, o: &[T; N]) -> Ordering { let a: &[T] = self; a.cmp(o) } }
    impl<T: Debug, const N: usize> Debug for [T; N] { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { Debug::fmt(&self[..], f) } }
    #[derive(Debug, Copy, Clone)] pub struct TryFromSliceError(());
    impl crate::fmt::Display for TryFromSliceError { fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result { f.pad("could not convert slice to array") } }
    impl From<super::convert::Infallible> for TryFromSliceError { fn from(x: super::convert::Infallible) -> TryFromSliceError { match x {} } }
    impl<T: Copy, const N: usize> TryFrom<&[T]> for [T; N] { type Error = TryFromSliceError; #[inline] fn try_from(slice: &[T]) -> Result<[T; N], TryFromSliceError> { if slice.len() == N { Ok(unsafe { *(slice.as_ptr() as *const [T; N]) }) } else { Err(TryFromSliceError(())) } } }
    impl<T: Copy, const N: usize> TryFrom<&mut [T]> for [T; N] { type Error = TryFromSliceError; #[inline] fn try_from(slice: &mut [T]) -> Result<[T; N], TryFromSliceError> { <Self>::try_from(&*slice) } }
    impl<'a, T, const N: usize> TryFrom<&'a [T]> for &'a [T; N] { type Error = TryFromSliceError; #[inline] fn try_from(slice: &'a [T]) -> Result<&'a [T; N], TryFromSliceError> { if slice.len() == N { Ok(unsafe { &*(slice.as_ptr() as *const [T; N]) }) } else { Err(TryFromSliceError(())) } } }
    impl<'a, T, const N: usize> TryFrom<&'a mut [T]> for &'a mut [T; N] { type Error = TryFromSliceError; #[inline] fn try_from(slice: &'a mut [T]) -> Result<&'a mut [T; N], TryFromSliceError> { if slice.len() == N { Ok(unsafe { &mut *(slice.as_mut_ptr() as *mut [T; N]) }) } else { Err(TryFromSliceError(())) } } }
    impl<T: Hash, const N: usize> Hash for [T; N] { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { let a: &[T] = self; a.hash(state) } }
    impl<T> Default for [T; 0] { #[inline] fn default() -> [T; 0] { [] } }
    macro_rules! defaults { ($(($n:literal $($x:tt)*))*) => { $( impl<T: Default> Default for [T; $n] { fn default() -> [T; $n] { [$(defaults!(@ $x)),*] } } )* }; (@ $x:tt) => { T::default() }; }
    defaults! { (1 _) (2 _ _) (3 _ _ _) (4 _ _ _ _) (5 _ _ _ _ _) (6 _ _ _ _ _ _) (7 _ _ _ _ _ _ _) (8 _ _ _ _ _ _ _ _) (9 _ _ _ _ _ _ _ _ _) (10 _ _ _ _ _ _ _ _ _ _) (11 _ _ _ _ _ _ _ _ _ _ _) (12 _ _ _ _ _ _ _ _ _ _ _ _) (13 _ _ _ _ _ _ _ _ _ _ _ _ _) (14 _ _ _ _ _ _ _ _ _ _ _ _ _ _) (15 _ _ _ _ _ _ _ _ _ _ _ _ _ _ _) (16 _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _) (17 _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _) (18 _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _) (19 _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _) (20 _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _) (21 _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _) (22 _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _) (23 _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _) (24 _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _) (25 _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _) (26 _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _) (27 _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _) (28 _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _) (29 _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _) (30 _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _) (31 _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _) (32 _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _ _) }
    impl<'a, T, const N: usize> IntoIterator for &'a [T; N] { type Item = &'a T; type IntoIter = Iter<'a, T>; #[inline] fn into_iter(self) -> Iter<'a, T> { self.iter() } }
    impl<'a, T, const N: usize> IntoIterator for &'a mut [T; N] { type Item = &'a mut T; type IntoIter = IterMut<'a, T>; #[inline] fn into_iter(self) -> IterMut<'a, T> { self.iter_mut() } }
    impl<T, const N: usize> [T; N] {
        #[inline] pub fn map<F: FnMut(T) -> U, U>(self, mut f: F) -> [U; N] { let a = ManuallyDrop::new(self); let p = &a as *const ManuallyDrop<[T; N]> as *const T; from_fn(|i| f(unsafe { p.add(i).read() })) }
        #[inline] pub const fn as_slice(&self) -> &[T] { self }
        #[inline] pub const fn as_mut_slice(&mut self) -> &mut [T] { self }
        #[inline] pub fn each_ref(&self) -> [&T; N] { from_fn(|i| &self[i]) }
        #[inline] pub fn each_mut(&mut self) -> [&mut T; N] { let p = self as *mut [T; N] as *mut T; from_fn(|i| unsafe { &mut *p.add(i) }) }
    }
    // A panic ends the program, so there is no half of an array to drop.
    #[inline] pub fn from_fn<T, const N: usize, F: FnMut(usize) -> T>(mut f: F) -> [T; N] {
        let mut a: ManuallyDrop<[T; N]>;
        let p = &mut a as *mut ManuallyDrop<[T; N]> as *mut T;
        let mut i = 0;
        while i < N { unsafe { p.add(i).write(f(i)); } i += 1; }
        ManuallyDrop::into_inner(a)
    }
    pub struct IntoIter<T, const N: usize> { data: ManuallyDrop<[T; N]>, start: usize, end: usize }
    impl<T, const N: usize> IntoIterator for [T; N] { type Item = T; type IntoIter = IntoIter<T, N>; #[inline] fn into_iter(self) -> IntoIter<T, N> { IntoIter { data: ManuallyDrop::new(self), start: 0, end: N } } }
    impl<T, const N: usize> IntoIter<T, N> { #[inline] fn at(&self, i: usize) -> *const T { unsafe { (&self.data as *const ManuallyDrop<[T; N]> as *const T).add(i) } } }
    impl<T, const N: usize> Iterator for IntoIter<T, N> { type Item = T;
        #[inline] fn next(&mut self) -> Option<T> { if self.start == self.end { None } else { let i = self.start; self.start = i + 1; Some(unsafe { self.at(i).read() }) } }
        #[inline] fn size_hint(&self) -> (usize, Option<usize>) { let n = self.end - self.start; (n, Some(n)) } }
    impl<T, const N: usize> DoubleEndedIterator for IntoIter<T, N> { #[inline] fn next_back(&mut self) -> Option<T> { if self.start == self.end { None } else { self.end -= 1; Some(unsafe { self.at(self.end).read() }) } } }
    impl<T, const N: usize> ExactSizeIterator for IntoIter<T, N> { #[inline] fn len(&self) -> usize { self.end - self.start } }
    impl<T: Clone, const N: usize> Clone for IntoIter<T, N> { fn clone(&self) -> Self {
        let mut r = IntoIter { data: unsafe { super::mem::MaybeUninit::uninit().assume_init() }, start: 0, end: 0 };
        let mut i = self.start; while i < self.end { unsafe { (r.at(r.end) as *mut T).write((*self.at(i)).clone()); } r.end += 1; i += 1; }
        r } }
    impl<T, const N: usize> IntoIter<T, N> { pub fn as_slice(&self) -> &[T] { unsafe { super::slice::from_raw_parts(self.at(self.start), self.end - self.start) } } pub fn as_mut_slice(&mut self) -> &mut [T] { unsafe { super::slice::from_raw_parts_mut(self.at(self.start) as *mut T, self.end - self.start) } } }
    impl<T: Debug, const N: usize> Debug for IntoIter<T, N> { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { f.debug_tuple("IntoIter").field(&self.as_slice()).finish() } }
    #[rustc_drops_only_contents] impl<T, const N: usize> Drop for IntoIter<T, N> { #[inline] fn drop(&mut self) { while let Some(_) = self.next() {} } }
}
// Modules of the numbers' names, and what the types themselves have.
macro_rules! float { ($t:ident [$($c:ident $v:literal)*] [$($i:ident $it:ty = $iv:expr;)*]) => {
    pub mod $t { pub mod consts { $( pub const $c: $t = $v; )* } $( pub const $i: $it = $t::$i; )* }
    impl $t { $( pub const $i: $it = $iv; )* }
} }
macro_rules! ints { ($($t:ident)*) => { $( pub mod $t { pub const MIN: $t = $t::MIN; pub const MAX: $t = $t::MAX; } )* } }
ints! { i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize }
macro_rules! floats { ($($t:ident [$($i:tt)*])*) => { $( float! { $t [
    PI 3.14159265358979323846264338327950288 TAU 6.28318530717958647692528676655900577 GOLDEN_RATIO 1.618033988749894848204586834365638118
    EULER_GAMMA 0.577215664901532860606512090082402431 FRAC_PI_2 1.57079632679489661923132169163975144
    FRAC_PI_3 1.04719755119659774615421446109316763 FRAC_PI_4 0.785398163397448309615660845819875721 FRAC_PI_6 0.52359877559829887307710723054658381
    FRAC_PI_8 0.39269908169872415480783042290993786 FRAC_1_PI 0.318309886183790671537767526745028724
    FRAC_1_SQRT_PI 0.564189583547756286948079451560772586 FRAC_1_SQRT_2PI 0.398942280401432677939946059934381868
    FRAC_2_PI 0.636619772367581343075535053490057448 FRAC_2_SQRT_PI 1.12837916709551257389615890312154517
    SQRT_2 1.41421356237309504880168872420969808 FRAC_1_SQRT_2 0.707106781186547524400844362104849039 SQRT_3 1.732050807568877293527446341505872367
    FRAC_1_SQRT_3 0.577350269189625764509148780501957456 SQRT_5 2.23606797749978969640917366873127623
    FRAC_1_SQRT_5 0.44721359549995793928183473374625524 E 2.71828182845904523536028747135266250 LOG2_10 3.32192809488736234787031942948939018
    LOG2_E 1.44269504088896340735992468100189214 LOG10_2 0.301029995663981195213738894724493027 LOG10_E 0.434294481903251827651128918916605082
    LN_2 0.693147180559945309417232121458176568 LN_10 2.30258509299404568401799145468436421]
    [RADIX u32 = 2; NAN $t = 0.0 / 0.0; INFINITY $t = 1.0 / 0.0; NEG_INFINITY $t = -1.0 / 0.0; $($i)*] } )* } }
floats! {
    f32 [SIGN_MASK u32 = 0x8000_0000; EXPONENT_MASK u32 = 0x7f80_0000; MANTISSA_MASK u32 = 0x007f_ffff; MANTISSA_DIGITS u32 = 24; DIGITS u32 = 6; EPSILON f32 = 1.19209290e-07; MIN f32 = -3.40282347e+38; MIN_POSITIVE f32 = 1.17549435e-38; MAX f32 = 3.40282347e+38; MIN_EXP i32 = -125; MAX_EXP i32 = 128; MIN_10_EXP i32 = -37; MAX_10_EXP i32 = 38;]
    f64 [SIGN_MASK u64 = 0x8000_0000_0000_0000; EXPONENT_MASK u64 = 0x7ff0_0000_0000_0000; MANTISSA_MASK u64 = 0x000f_ffff_ffff_ffff; MANTISSA_DIGITS u32 = 53; DIGITS u32 = 15; EPSILON f64 = 2.2204460492503131e-16; MIN f64 = -1.7976931348623157e+308; MIN_POSITIVE f64 = 2.2250738585072014e-308; MAX f64 = 1.7976931348623157e+308; MIN_EXP i32 = -1021; MAX_EXP i32 = 1024; MIN_10_EXP i32 = -307; MAX_10_EXP i32 = 308;]
}
/// Functions on floats that the target has in its libm, or that are in here where it has none.
#[cfg(not(target_arch = "wasm32"))]
mod cmath {
    #[cfg(target_vendor = "apple")] unsafe extern "C" { pub fn cbrt(x: f64) -> f64; pub fn cbrtf(x: f32) -> f32; }
    #[cfg(not(target_vendor = "apple"))] pub(crate) use crate::libm::{cbrt, cbrtf};
    unsafe extern "C" {
    pub fn acos(x: f64) -> f64; pub fn acosh(x: f64) -> f64; pub fn asin(x: f64) -> f64; pub fn asinh(x: f64) -> f64; pub fn atan(x: f64) -> f64; pub fn cosh(x: f64) -> f64; pub fn expm1(x: f64) -> f64; pub fn log1p(x: f64) -> f64; pub fn sinh(x: f64) -> f64; pub fn tan(x: f64) -> f64; pub fn tanh(x: f64) -> f64; pub fn sin(x: f64) -> f64; pub fn cos(x: f64) -> f64; pub fn exp(x: f64) -> f64; pub fn exp2(x: f64) -> f64; pub fn log(x: f64) -> f64; pub fn log2(x: f64) -> f64; pub fn log10(x: f64) -> f64; pub fn atan2(x: f64, y: f64) -> f64; pub fn hypot(x: f64, y: f64) -> f64; pub fn pow(x: f64, y: f64) -> f64;
    pub fn acosf(x: f32) -> f32; pub fn acoshf(x: f32) -> f32; pub fn asinf(x: f32) -> f32; pub fn asinhf(x: f32) -> f32; pub fn atanf(x: f32) -> f32; pub fn coshf(x: f32) -> f32; pub fn expm1f(x: f32) -> f32; pub fn log1pf(x: f32) -> f32; pub fn sinhf(x: f32) -> f32; pub fn tanf(x: f32) -> f32; pub fn tanhf(x: f32) -> f32; pub fn sinf(x: f32) -> f32; pub fn cosf(x: f32) -> f32; pub fn expf(x: f32) -> f32; pub fn exp2f(x: f32) -> f32; pub fn logf(x: f32) -> f32; pub fn log2f(x: f32) -> f32; pub fn log10f(x: f32) -> f32; pub fn atan2f(x: f32, y: f32) -> f32; pub fn hypotf(x: f32, y: f32) -> f32; pub fn powf(x: f32, y: f32) -> f32;
} }
#[cfg(target_arch = "wasm32")]
mod cmath { pub use crate::libm::*; }
pub mod num {
    pub use crate::nonzero::*;
    pub(crate) use crate::imp_ as imp;
    use super::{cmp::Ordering, intrinsics, mem::transmute};
    pub use crate::num_::{IntErrorKind, ParseFloatError, ParseIntError, TryFromIntError};
    pub(crate) use crate::num_::FloatErrorKind;
    pub use crate::{saturating::Saturating, wrapping::Wrapping};
    impl From<super::convert::Infallible> for TryFromIntError { fn from(x: super::convert::Infallible) -> TryFromIntError { match x {} } }
    macro_rules! tries { ($($k:ident: $s:ident => $($d:ident)*;)*) => { $($( impl TryFrom<$s> for $d { type Error = TryFromIntError; #[inline] fn try_from(u: $s) -> Result<$d, TryFromIntError> { tries!(@ $k u $s $d) } } )*)* };
        (@ all $u:ident $s:ident $d:ident) => { Ok($u as $d) };
        (@ low $u:ident $s:ident $d:ident) => { if $u >= 0 { Ok($u as $d) } else { Err(TryFromIntError(IntErrorKind::NegOverflow)) } };
        (@ up $u:ident $s:ident $d:ident) => { if $u > $d::MAX as $s { Err(TryFromIntError(IntErrorKind::PosOverflow)) } else { Ok($u as $d) } };
        (@ both $u:ident $s:ident $d:ident) => { if $u < $d::MIN as $s { Err(TryFromIntError(IntErrorKind::NegOverflow)) } else if $u > $d::MAX as $s { Err(TryFromIntError(IntErrorKind::PosOverflow)) } else { Ok($u as $d) } } }
    // Those that `From` does not have; by bounds as in the real core.
    tries! { up: u8 => i8; up: u16 => u8 i8 i16; up: u32 => u8 u16 i8 i16 i32; up: u64 => u8 u16 u32 i8 i16 i32 i64; up: u128 => u8 u16 u32 u64 i8 i16 i32 i64 i128;
        both: i16 => i8 u8; both: i32 => i8 i16 u8 u16; both: i64 => i8 i16 i32 u8 u16 u32; both: i128 => i8 i16 i32 i64 u8 u16 u32 u64;
        low: i8 => u8 u16 u32 u64 u128; low: i16 => u16 u32 u64 u128; low: i32 => u32 u64 u128; low: i64 => u64 u128; low: i128 => u128; up: usize => isize; low: isize => usize; }
    #[cfg(target_pointer_width = "32")] tries! { up: usize => u8 u16 i8 i16 i32; all: usize => u32 u64 u128 i64 i128; both: isize => u8 u16 i8 i16; low: isize => u32 u64 u128; all: isize => i32 i64 i128;
        all: u32 => usize; up: u64 => usize isize; up: u128 => usize isize; low: i8 => usize; low: i16 => usize; low: i32 => usize; both: i64 => usize isize; both: i128 => usize isize; all: u16 => isize; up: u32 => isize; all: i32 => isize; }
    #[cfg(target_pointer_width = "64")] tries! { up: usize => u8 u16 u32 i8 i16 i32 i64; all: usize => u64 u128 i128; both: isize => u8 u16 u32 i8 i16 i32; low: isize => u64 u128; all: isize => i64 i128;
        all: u32 => usize isize; all: u64 => usize; up: u128 => usize isize; low: i8 => usize; low: i16 => usize; low: i32 => usize; low: i64 => usize; both: i128 => usize isize; all: u16 => isize; up: u64 => isize; all: i32 => isize; all: i64 => isize; }
    macro_rules! bools { ($($t:ident)*) => { $( impl TryFrom<$t> for bool { type Error = TryFromIntError; #[inline] fn try_from(i: $t) -> Result<bool, TryFromIntError> { match i { 0 => Ok(false), 1 => Ok(true), _ => Err(TryFromIntError(if i > 0 { IntErrorKind::PosOverflow } else { IntErrorKind::NegOverflow })) } } } )* } }
    bools! { u128 u64 u32 u16 u8 i128 i64 i32 i16 i8 }
    #[derive(Copy, Clone, PartialEq, Eq, Debug)] pub enum FpCategory { Nan, Infinite, Zero, Subnormal, Normal }
    pub trait FloatToInt<Int> { unsafe fn to_int_unchecked(self) -> Int; }
    macro_rules! to_int { ($($t:ident)*) => { $( impl FloatToInt<$t> for f32 { #[inline] unsafe fn to_int_unchecked(self) -> $t { self as $t } } impl FloatToInt<$t> for f64 { #[inline] unsafe fn to_int_unchecked(self) -> $t { self as $t } } )* } }
    to_int! { i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize }
    macro_rules! float { ($t:ident $u:ident $i:ident $n:literal $m:literal $e:literal) => { impl $t {
        const SIGN: $u = 1 << $n * 8 - 1; const MAN: $u = (1 << $m) - 1; const EXP: $u = $e << $m;
        #[inline] pub const fn to_bits(self) -> $u { unsafe { transmute(self) } }
        #[inline] pub const fn from_bits(v: $u) -> $t { unsafe { transmute(v) } }
        #[inline] pub const fn to_be_bytes(self) -> [u8; $n] { self.to_bits().to_be_bytes() }
        #[inline] pub const fn to_le_bytes(self) -> [u8; $n] { self.to_bits().to_le_bytes() }
        #[inline] pub const fn to_ne_bytes(self) -> [u8; $n] { self.to_bits().to_ne_bytes() }
        #[inline] pub const fn from_be_bytes(bytes: [u8; $n]) -> $t { $t::from_bits($u::from_be_bytes(bytes)) }
        #[inline] pub const fn from_le_bytes(bytes: [u8; $n]) -> $t { $t::from_bits($u::from_le_bytes(bytes)) }
        #[inline] pub const fn from_ne_bytes(bytes: [u8; $n]) -> $t { $t::from_bits($u::from_ne_bytes(bytes)) }
        #[inline] pub const fn is_nan(self) -> bool { self != self }
        #[inline] pub const fn is_infinite(self) -> bool { self == $t::INFINITY || self == $t::NEG_INFINITY }
        #[inline] pub const fn is_finite(self) -> bool { self.abs() < $t::INFINITY }
        #[inline] pub const fn is_subnormal(self) -> bool { let b = self.to_bits(); b & $t::EXP == 0 && b & $t::MAN != 0 }
        #[inline] pub const fn is_normal(self) -> bool { let e = self.to_bits() & $t::EXP; e != 0 && e != $t::EXP }
        pub const fn classify(self) -> FpCategory { let b = self.to_bits(); let (m, e) = (b & $t::MAN, b & $t::EXP); if e == $t::EXP { if m == 0 { FpCategory::Infinite } else { FpCategory::Nan } } else if e == 0 { if m == 0 { FpCategory::Zero } else { FpCategory::Subnormal } } else { FpCategory::Normal } }
        #[inline] pub const fn is_sign_negative(self) -> bool { self.to_bits() & $t::SIGN != 0 }
        #[inline] pub const fn is_sign_positive(self) -> bool { !self.is_sign_negative() }
        pub const fn next_up(self) -> $t { let b = self.to_bits(); if self.is_nan() || b == $t::EXP { return self; } let a = b & !$t::SIGN; $t::from_bits(if a == 0 { 1 } else if b == a { b + 1 } else { b - 1 }) }
        pub const fn next_down(self) -> $t { -(-self).next_up() }
        #[inline] pub const fn recip(self) -> $t { 1.0 / self }
        #[inline] pub const fn max(self, other: $t) -> $t { if self != self || other >= self { other } else { self } }
        #[inline] pub const fn min(self, other: $t) -> $t { if self != self || other <= self { other } else { self } }
        #[inline] pub unsafe fn to_int_unchecked<Int>(self) -> Int where $t: FloatToInt<Int> { FloatToInt::to_int_unchecked(self) }
        pub const fn total_cmp(&self, other: &$t) -> Ordering { let mut l = self.to_bits() as $i; let mut r = other.to_bits() as $i; l ^= ((l >> $n * 8 - 1) as $u >> 1) as $i; r ^= ((r >> $n * 8 - 1) as $u >> 1) as $i; if l < r { Ordering::Less } else if l == r { Ordering::Equal } else { Ordering::Greater } }
        pub const fn clamp(self, min: $t, max: $t) -> $t { assert!(min <= max, "min > max, or either was NaN"); if self < min { min } else if self > max { max } else { self } }
        #[inline] pub const fn abs(self) -> $t { intrinsics::fabs(self) }
        #[inline] pub const fn signum(self) -> $t { if self != self { $t::NAN } else { $t::copysign(1.0, self) } }
        #[inline] pub const fn copysign(self, sign: $t) -> $t { $t::from_bits(self.to_bits() & !$t::SIGN | sign.to_bits() & $t::SIGN) }
        #[inline] pub const fn floor(self) -> $t { intrinsics::floor(self) }
        #[inline] pub const fn ceil(self) -> $t { intrinsics::ceil(self) }
        #[inline] pub const fn trunc(self) -> $t { intrinsics::trunc(self) }
        #[inline] pub const fn round(self) -> $t { intrinsics::round(self) }
        #[inline] pub const fn round_ties_even(self) -> $t { intrinsics::round_ties_even(self) }
        #[inline] pub const fn fract(self) -> $t { self - self.trunc() }
        #[inline] pub fn sqrt(self) -> $t { intrinsics::sqrt(self) }
        #[inline] pub const fn mul_add(self, a: $t, b: $t) -> $t { intrinsics::fma(self, a, b) }
        pub fn powi(self, n: i32) -> $t { let (mut a, mut b, mut r) = (self, n, 1.0); loop { if b & 1 != 0 { r *= a; } b /= 2; if b == 0 { break; } a *= a; } if n < 0 { 1.0 / r } else { r } }
        pub fn div_euclid(self, rhs: $t) -> $t { let q = (self / rhs).trunc(); if self % rhs < 0.0 { return if rhs > 0.0 { q - 1.0 } else { q + 1.0 }; } q }
        pub fn rem_euclid(self, rhs: $t) -> $t { let r = self % rhs; if r < 0.0 { r + rhs.abs() } else { r } }
    } } }
    float! { f32 u32 i32 4 23 255 }
    float! { f64 u64 i64 8 52 2047 }
    impl f32 {
        #[inline] pub const fn midpoint(self, other: f32) -> f32 { ((self as f64 + other as f64) / 2.0) as f32 }
        #[inline] pub const fn to_degrees(self) -> f32 { self * 57.2957795130823208767981548141051703 }
        #[inline] pub const fn to_radians(self) -> f32 { self * (super::f32::consts::PI / 180.0) }
    }
    impl f64 {
        pub const fn midpoint(self, other: f64) -> f64 { let s = self + other; if s.is_finite() { s * 0.5 } else { self * 0.5 + other * 0.5 } }
        #[inline] pub const fn to_degrees(self) -> f64 { self * (180.0 / super::f64::consts::PI) }
        #[inline] pub const fn to_radians(self) -> f64 { self * (super::f64::consts::PI / 180.0) }
    }
    macro_rules! math { ($t:ident $hypot:ident $atan2:ident $($n:ident $f:ident)*) => { impl $t {
        #[inline] pub fn exp(self) -> $t { intrinsics::exp(self) } #[inline] pub fn exp2(self) -> $t { intrinsics::exp2(self) } #[inline] pub fn ln(self) -> $t { intrinsics::log(self) } #[inline] pub fn log2(self) -> $t { intrinsics::log2(self) } #[inline] pub fn log10(self) -> $t { intrinsics::log10(self) } #[inline] pub fn sin(self) -> $t { intrinsics::sin(self) } #[inline] pub fn cos(self) -> $t { intrinsics::cos(self) }
        #[inline] pub fn powf(self, n: $t) -> $t { intrinsics::powf(self, n) } #[inline] pub fn log(self, base: $t) -> $t { self.ln() / base.ln() } #[inline] pub fn sin_cos(self) -> ($t, $t) { (self.sin(), self.cos()) }
        $( #[inline] pub fn $n(self) -> $t { unsafe { super::cmath::$f(self) } } )*
        #[inline] pub fn hypot(self, other: $t) -> $t { unsafe { super::cmath::$hypot(self, other) } } #[inline] pub fn atan2(self, other: $t) -> $t { unsafe { super::cmath::$atan2(self, other) } }
        pub fn atanh(self) -> $t { 0.5 * ((2.0 * self) / (1.0 - self)).ln_1p() }
        pub fn abs_sub(self, other: $t) -> $t { if self != self || other != other { self + other } else if self > other { self - other } else { 0.0 } }
    } } }
    math! { f32 hypotf atan2f cbrt cbrtf tan tanf asin asinf acos acosf atan atanf exp_m1 expm1f ln_1p log1pf sinh sinhf cosh coshf tanh tanhf asinh asinhf acosh acoshf }
    math! { f64 hypot atan2 cbrt cbrt tan tan asin asin acos acos atan atan exp_m1 expm1 ln_1p log1p sinh sinh cosh cosh tanh tanh asinh asinh acosh acosh }
    // `$u`, `$i`: the unsigned and the signed type of this size, `$n` its bytes.
    macro_rules! ints { ($($t:ident $u:ident $i:ident $n:literal $k:tt)*) => { $( impl $t {
        #[inline] pub const fn min_value() -> $t { $t::MIN } #[inline] pub const fn max_value() -> $t { $t::MAX }
        #[inline] pub const fn count_ones(self) -> u32 { intrinsics::ctpop(self) }
        #[inline] pub const fn count_zeros(self) -> u32 { intrinsics::ctpop(!self) }
        #[inline] pub const fn leading_zeros(self) -> u32 { intrinsics::ctlz(self) }
        #[inline] pub const fn trailing_zeros(self) -> u32 { intrinsics::cttz(self) }
        #[inline] pub const fn leading_ones(self) -> u32 { intrinsics::ctlz(!self) }
        #[inline] pub const fn trailing_ones(self) -> u32 { intrinsics::cttz(!self) }
        #[inline] pub const fn rotate_left(self, n: u32) -> $t { intrinsics::rotate_left(self, n) }
        #[inline] pub const fn rotate_right(self, n: u32) -> $t { intrinsics::rotate_right(self, n) }
        #[inline] pub const fn swap_bytes(self) -> $t { intrinsics::bswap(self) }
        #[inline] pub const fn reverse_bits(self) -> $t { intrinsics::bitreverse(self) }
        #[inline] pub const fn from_be(x: $t) -> $t { intrinsics::bswap(x) } #[inline] pub const fn from_le(x: $t) -> $t { x }
        #[inline] pub const fn to_be(self) -> $t { intrinsics::bswap(self) } #[inline] pub const fn to_le(self) -> $t { self }
        #[inline] pub const fn to_be_bytes(self) -> [u8; $n] { unsafe { transmute(self.to_be()) } }
        #[inline] pub const fn to_le_bytes(self) -> [u8; $n] { unsafe { transmute(self) } }
        #[inline] pub const fn to_ne_bytes(self) -> [u8; $n] { unsafe { transmute(self) } }
        #[inline] pub const fn from_be_bytes(bytes: [u8; $n]) -> $t { $t::from_be($t::from_ne_bytes(bytes)) }
        #[inline] pub const fn from_le_bytes(bytes: [u8; $n]) -> $t { $t::from_ne_bytes(bytes) }
        #[inline] pub const fn from_ne_bytes(bytes: [u8; $n]) -> $t { unsafe { transmute(bytes) } }
        #[inline] pub const fn overflowing_add(self, rhs: $t) -> ($t, bool) { intrinsics::add_with_overflow(self, rhs) }
        #[inline] pub const fn overflowing_sub(self, rhs: $t) -> ($t, bool) { intrinsics::sub_with_overflow(self, rhs) }
        #[inline] pub const fn overflowing_mul(self, rhs: $t) -> ($t, bool) { intrinsics::mul_with_overflow(self, rhs) }
        #[inline] pub const fn overflowing_shl(self, rhs: u32) -> ($t, bool) { (self << (rhs & $n * 8 - 1), rhs >= $n * 8) }
        #[inline] pub const fn overflowing_shr(self, rhs: u32) -> ($t, bool) { (self >> (rhs & $n * 8 - 1), rhs >= $n * 8) }
        #[inline] pub const fn checked_add(self, rhs: $t) -> Option<$t> { let (r, o) = intrinsics::add_with_overflow(self, rhs); if o { None } else { Some(r) } }
        #[inline] pub const fn checked_sub(self, rhs: $t) -> Option<$t> { let (r, o) = intrinsics::sub_with_overflow(self, rhs); if o { None } else { Some(r) } }
        #[inline] pub const fn checked_mul(self, rhs: $t) -> Option<$t> { let (r, o) = intrinsics::mul_with_overflow(self, rhs); if o { None } else { Some(r) } }
        #[inline] pub const fn checked_shl(self, rhs: u32) -> Option<$t> { if rhs < $n * 8 { Some(self << rhs) } else { None } }
        #[inline] pub const fn checked_shr(self, rhs: u32) -> Option<$t> { if rhs < $n * 8 { Some(self >> rhs) } else { None } }
        #[inline] pub const fn wrapping_add(self, rhs: $t) -> $t { self.wrapping_add(rhs) }
        #[inline] pub const fn wrapping_sub(self, rhs: $t) -> $t { self.wrapping_sub(rhs) }
        #[inline] pub const fn wrapping_mul(self, rhs: $t) -> $t { self.wrapping_mul(rhs) }
        #[inline] pub const fn wrapping_neg(self) -> $t { self.wrapping_neg() }
        #[inline] pub const fn wrapping_shl(self, rhs: u32) -> $t { self << (rhs & $n * 8 - 1) }
        #[inline] pub const fn wrapping_shr(self, rhs: u32) -> $t { self >> (rhs & $n * 8 - 1) }
        #[inline] pub const unsafe fn unchecked_add(self, rhs: $t) -> $t { self.wrapping_add(rhs) }
        #[inline] pub const unsafe fn unchecked_sub(self, rhs: $t) -> $t { self.wrapping_sub(rhs) }
        #[inline] pub const unsafe fn unchecked_mul(self, rhs: $t) -> $t { self.wrapping_mul(rhs) }
        #[inline] pub const fn saturating_add(self, rhs: $t) -> $t { let (r, o) = intrinsics::add_with_overflow(self, rhs); if !o { r } else { ints!(@ $k self < 0, $t::MIN, $t::MAX, $t::MAX) } }
        #[inline] pub const fn saturating_sub(self, rhs: $t) -> $t { let (r, o) = intrinsics::sub_with_overflow(self, rhs); if !o { r } else { ints!(@ $k self < 0, $t::MIN, $t::MAX, 0) } }
        #[inline] pub const fn saturating_mul(self, rhs: $t) -> $t { let (r, o) = intrinsics::mul_with_overflow(self, rhs); if !o { r } else { ints!(@ $k (self < 0) != (rhs < 0), $t::MIN, $t::MAX, $t::MAX) } }
        #[rustc_inherit_overflow_checks] pub const fn pow(self, exp: u32) -> $t { let (mut b, mut n, mut r) = (self, exp, 1); if n == 0 { return 1; } while n > 1 { if n & 1 != 0 { r = r * b; } n >>= 1; b = b * b; } r * b }
        pub const fn wrapping_pow(self, exp: u32) -> $t { self.overflowing_pow(exp).0 }
        pub const fn overflowing_pow(self, exp: u32) -> ($t, bool) { let (mut b, mut n, mut r, mut o) = (self, exp, 1, false); if n == 0 { return (1, false); } while n > 1 { if n & 1 != 0 { let x = b.overflowing_mul(r); r = x.0; o |= x.1; } n >>= 1; let x = b.overflowing_mul(b); b = x.0; o |= x.1; } let x = b.overflowing_mul(r); (x.0, o | x.1) }
        pub const fn checked_pow(self, exp: u32) -> Option<$t> { let (r, o) = self.overflowing_pow(exp); if o { None } else { Some(r) } }
        pub const fn saturating_pow(self, exp: u32) -> $t { let (r, o) = self.overflowing_pow(exp); if !o { r } else { ints!(@ $k self < 0 && exp & 1 != 0, $t::MIN, $t::MAX, $t::MAX) } }
        #[track_caller] pub const fn isqrt(self) -> $t { if ints!(@ $k self < 0, true, false, false) { panic!("argument of integer square root cannot be negative"); } let (mut x, mut r) = (self as $u, 0 as $u); if x == 0 { return 0; } let mut b = (1 as $u) << (($n * 8 - 1 - x.leading_zeros()) & !1); while b != 0 { if x >= r + b { x -= r + b; r = (r >> 1) + b; } else { r >>= 1; } b >>= 2; } r as $t }
        pub const fn checked_ilog2(self) -> Option<u32> { if self <= 0 { None } else { Some($n * 8 - 1 - self.leading_zeros()) } }
        #[track_caller] pub const fn ilog2(self) -> u32 { assert!(self > 0, "argument of integer logarithm must be positive"); $n * 8 - 1 - self.leading_zeros() }
        pub const fn checked_ilog(self, base: $t) -> Option<u32> { if self <= 0 || base <= 1 { return None; } let (mut x, mut n) = (self, 0); while x >= base { x /= base; n += 1; } Some(n) }
        #[track_caller] pub const fn ilog(self, base: $t) -> u32 { assert!(base >= 2, "base of integer logarithm must be at least 2"); match self.checked_ilog(base) { Some(n) => n, None => panic!("argument of integer logarithm must be positive") } }
        pub const fn checked_ilog10(self) -> Option<u32> { self.checked_ilog(10) }
        #[track_caller] pub const fn ilog10(self) -> u32 { match self.checked_ilog(10) { Some(n) => n, None => panic!("argument of integer logarithm must be positive") } }
        ints! { $k $t $u $i $n }
    } )* };
    (@ s $c:expr, $a:expr, $b:expr, $d:expr) => { if $c { $a } else { $b } };
    (@ u $c:expr, $a:expr, $b:expr, $d:expr) => { $d };
    (u $t:ident $u:ident $i:ident $n:literal) => {
        #[inline] pub const fn checked_div(self, rhs: $t) -> Option<$t> { if rhs == 0 { None } else { Some(self / rhs) } }
        #[inline] pub const fn checked_rem(self, rhs: $t) -> Option<$t> { if rhs == 0 { None } else { Some(self % rhs) } }
        #[inline] pub const fn checked_div_euclid(self, rhs: $t) -> Option<$t> { self.checked_div(rhs) }
        #[inline] pub const fn checked_rem_euclid(self, rhs: $t) -> Option<$t> { self.checked_rem(rhs) }
        #[inline] #[track_caller] pub const fn wrapping_div(self, rhs: $t) -> $t { self / rhs } #[inline] #[track_caller] pub const fn wrapping_rem(self, rhs: $t) -> $t { self % rhs }
        #[inline] #[track_caller] pub const fn overflowing_div(self, rhs: $t) -> ($t, bool) { (self / rhs, false) } #[inline] #[track_caller] pub const fn overflowing_rem(self, rhs: $t) -> ($t, bool) { (self % rhs, false) }
        #[inline] #[track_caller] pub const fn saturating_div(self, rhs: $t) -> $t { self / rhs }
        #[inline] #[track_caller] pub const fn div_euclid(self, rhs: $t) -> $t { self / rhs } #[inline] #[track_caller] pub const fn rem_euclid(self, rhs: $t) -> $t { self % rhs }
        #[inline] pub const fn checked_neg(self) -> Option<$t> { if self == 0 { Some(0) } else { None } }
        #[inline] pub const fn overflowing_neg(self) -> ($t, bool) { (self.wrapping_neg(), self != 0) }
        #[inline] pub const fn abs_diff(self, other: $t) -> $t { if self < other { other - self } else { self - other } }
        #[inline] pub const fn is_power_of_two(self) -> bool { intrinsics::ctpop(self) == 1 }
        pub const fn checked_next_power_of_two(self) -> Option<$t> { if self <= 1 { return Some(1); } let n = (self - 1).leading_zeros(); if n == 0 { None } else { Some(1 << $n * 8 - n) } }
        #[rustc_inherit_overflow_checks] pub const fn next_power_of_two(self) -> $t { match self.checked_next_power_of_two() { Some(x) => x, None => $t::MAX + 1 } }
        #[track_caller] pub const fn div_ceil(self, rhs: $t) -> $t { let q = self / rhs; if self % rhs != 0 { q + 1 } else { q } }
        #[inline] pub const fn is_multiple_of(self, rhs: $t) -> bool { if rhs == 0 { self == 0 } else { self % rhs == 0 } }
        #[rustc_inherit_overflow_checks] pub const fn next_multiple_of(self, rhs: $t) -> $t { match self % rhs { 0 => self, r => self + (rhs - r) } }
        pub const fn checked_next_multiple_of(self, rhs: $t) -> Option<$t> { if rhs == 0 { return None; } match self % rhs { 0 => Some(self), r => self.checked_add(rhs - r) } }
        #[inline] pub const fn midpoint(self, rhs: $t) -> $t { ((self ^ rhs) >> 1) + (self & rhs) }
        #[inline] pub const fn cast_signed(self) -> $i { self as $i }
        #[inline] pub const fn wrapping_add_signed(self, rhs: $i) -> $t { self.wrapping_add(rhs as $t) }
        #[inline] pub const fn overflowing_add_signed(self, rhs: $i) -> ($t, bool) { let (r, o) = self.overflowing_add(rhs as $t); (r, o != (rhs < 0)) }
        #[inline] pub const fn checked_add_signed(self, rhs: $i) -> Option<$t> { let (r, o) = self.overflowing_add_signed(rhs); if o { None } else { Some(r) } }
        #[inline] pub const fn saturating_add_signed(self, rhs: $i) -> $t { let (r, o) = self.overflowing_add_signed(rhs); if !o { r } else if rhs < 0 { 0 } else { $t::MAX } }
        #[inline] pub const fn checked_signed_diff(self, rhs: $t) -> Option<$i> { let r = self.wrapping_sub(rhs) as $i; if (self >= rhs) == (r < 0) { None } else { Some(r) } }
        #[inline] pub const fn carrying_add(self, rhs: $t, carry: bool) -> ($t, bool) { let (a, x) = self.overflowing_add(rhs); let (r, y) = a.overflowing_add(carry as $t); (r, x | y) }
        #[inline] pub const fn borrowing_sub(self, rhs: $t, borrow: bool) -> ($t, bool) { let (a, x) = self.overflowing_sub(rhs); let (r, y) = a.overflowing_sub(borrow as $t); (r, x | y) }
    };
    (s $t:ident $u:ident $i:ident $n:literal) => {
        #[inline] pub const fn checked_div(self, rhs: $t) -> Option<$t> { if rhs == 0 || rhs == -1 && self == $t::MIN { None } else { Some(self / rhs) } }
        #[inline] pub const fn checked_rem(self, rhs: $t) -> Option<$t> { if rhs == 0 || rhs == -1 && self == $t::MIN { None } else { Some(self % rhs) } }
        #[inline] pub const fn checked_div_euclid(self, rhs: $t) -> Option<$t> { if rhs == 0 || rhs == -1 && self == $t::MIN { None } else { Some(self.div_euclid(rhs)) } }
        #[inline] pub const fn checked_rem_euclid(self, rhs: $t) -> Option<$t> { if rhs == 0 || rhs == -1 && self == $t::MIN { None } else { Some(self.rem_euclid(rhs)) } }
        #[inline] #[track_caller] pub const fn overflowing_div(self, rhs: $t) -> ($t, bool) { if rhs == -1 && self == $t::MIN { (self, true) } else { (self / rhs, false) } }
        #[inline] #[track_caller] pub const fn overflowing_rem(self, rhs: $t) -> ($t, bool) { if rhs == -1 { (0, self == $t::MIN) } else { (self % rhs, false) } }
        #[inline] #[track_caller] pub const fn wrapping_div(self, rhs: $t) -> $t { self.overflowing_div(rhs).0 } #[inline] #[track_caller] pub const fn wrapping_rem(self, rhs: $t) -> $t { if rhs == -1 { 0 } else { self % rhs } }
        #[inline] #[track_caller] pub const fn saturating_div(self, rhs: $t) -> $t { if rhs == -1 && self == $t::MIN { $t::MAX } else { self / rhs } }
        #[track_caller] pub const fn div_euclid(self, rhs: $t) -> $t { let q = self / rhs; if self % rhs < 0 { if rhs > 0 { q - 1 } else { q + 1 } } else { q } }
        #[track_caller] pub const fn rem_euclid(self, rhs: $t) -> $t { let r = self % rhs; if r < 0 { r.wrapping_add(rhs.wrapping_abs()) } else { r } }
        #[inline] #[rustc_inherit_overflow_checks] pub const fn abs(self) -> $t { if self < 0 { -self } else { self } }
        #[inline] pub const fn wrapping_abs(self) -> $t { if self < 0 { self.wrapping_neg() } else { self } }
        #[inline] pub const fn unsigned_abs(self) -> $u { self.wrapping_abs() as $u }
        #[inline] pub const fn overflowing_abs(self) -> ($t, bool) { (self.wrapping_abs(), self == $t::MIN) }
        #[inline] pub const fn checked_abs(self) -> Option<$t> { if self == $t::MIN { None } else { Some(self.wrapping_abs()) } }
        #[inline] pub const fn saturating_abs(self) -> $t { if self == $t::MIN { $t::MAX } else { self.wrapping_abs() } }
        #[inline] pub const fn overflowing_neg(self) -> ($t, bool) { (self.wrapping_neg(), self == $t::MIN) }
        #[inline] pub const fn checked_neg(self) -> Option<$t> { if self == $t::MIN { None } else { Some(-self) } }
        #[inline] pub const fn saturating_neg(self) -> $t { if self == $t::MIN { $t::MAX } else { -self } }
        #[inline] pub const fn signum(self) -> $t { (self > 0) as $t - (self < 0) as $t }
        #[inline] pub const fn is_positive(self) -> bool { self > 0 } #[inline] pub const fn is_negative(self) -> bool { self < 0 }
        #[inline] pub const fn abs_diff(self, other: $t) -> $u { if self < other { (other as $u).wrapping_sub(self as $u) } else { (self as $u).wrapping_sub(other as $u) } }
        pub const fn checked_isqrt(self) -> Option<$t> { if self < 0 { None } else { Some(self.isqrt()) } }
        #[inline] pub const fn midpoint(self, rhs: $t) -> $t { let f = ((self ^ rhs) >> 1) + (self & rhs); f + (f < 0 && (self ^ rhs) & 1 != 0) as $t }
        #[inline] pub const fn cast_unsigned(self) -> $u { self as $u }
        #[inline] pub const fn wrapping_add_unsigned(self, rhs: $u) -> $t { self.wrapping_add(rhs as $t) }
        #[inline] pub const fn wrapping_sub_unsigned(self, rhs: $u) -> $t { self.wrapping_sub(rhs as $t) }
        #[inline] pub const fn overflowing_add_unsigned(self, rhs: $u) -> ($t, bool) { let r = rhs as $t; let (x, o) = self.overflowing_add(r); (x, o != (r < 0)) }
        #[inline] pub const fn overflowing_sub_unsigned(self, rhs: $u) -> ($t, bool) { let r = rhs as $t; let (x, o) = self.overflowing_sub(r); (x, o != (r < 0)) }
        #[inline] pub const fn checked_add_unsigned(self, rhs: $u) -> Option<$t> { let (r, o) = self.overflowing_add_unsigned(rhs); if o { None } else { Some(r) } }
        #[inline] pub const fn checked_sub_unsigned(self, rhs: $u) -> Option<$t> { let (r, o) = self.overflowing_sub_unsigned(rhs); if o { None } else { Some(r) } }
        #[inline] pub const fn saturating_add_unsigned(self, rhs: $u) -> $t { let (r, o) = self.overflowing_add_unsigned(rhs); if o { $t::MAX } else { r } }
        #[inline] pub const fn saturating_sub_unsigned(self, rhs: $u) -> $t { let (r, o) = self.overflowing_sub_unsigned(rhs); if o { $t::MIN } else { r } }
    } }
    ints! { i8 u8 i8 1 s i16 u16 i16 2 s i32 u32 i32 4 s i64 u64 i64 8 s i128 u128 i128 16 s u8 u8 i8 1 u u16 u16 i16 2 u u32 u32 i32 4 u u64 u64 i64 8 u u128 u128 i128 16 u }
    #[cfg(target_pointer_width = "64")] ints! { isize usize isize 8 s usize usize isize 8 u }
    #[cfg(target_pointer_width = "32")] ints! { isize usize isize 4 s usize usize isize 4 u }
}
pub mod sync { pub use crate::arc::{Arc, UniqueArc, Weak}; pub use crate::once::{Once, OnceState}; pub mod atomic {
    use super::super::{cell::UnsafeCell, marker::{Send, Sync}, intrinsics::{self, AtomicOrdering as AO}};
    #[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)] pub enum Ordering { Relaxed, Release, Acquire, AcqRel, SeqCst }
    #[track_caller] pub fn fence(order: Ordering) { unsafe { match order { Ordering::Relaxed => panic!("there is no such thing as a relaxed fence"), Ordering::Release => intrinsics::atomic_fence::<{ AO::Release }>(), Ordering::Acquire => intrinsics::atomic_fence::<{ AO::Acquire }>(), Ordering::AcqRel => intrinsics::atomic_fence::<{ AO::AcqRel }>(), Ordering::SeqCst => intrinsics::atomic_fence::<{ AO::SeqCst }>() } } }
    #[track_caller] pub fn compiler_fence(order: Ordering) { if let Ordering::Relaxed = order { panic!("there is no such thing as a relaxed compiler fence"); } unsafe { intrinsics::atomic_singlethreadfence::<{ AO::SeqCst }>() } }
    #[track_caller] fn check(success: Ordering, failure: Ordering) { match failure { Ordering::Release => panic!("there is no such thing as a release failure ordering"), Ordering::AcqRel => panic!("there is no such thing as an acquire-release failure ordering"), _ => {} } }
    fn strongest(order: Ordering) -> Ordering { match order { Ordering::Release | Ordering::Relaxed => Ordering::Relaxed, Ordering::SeqCst => Ordering::SeqCst, _ => Ordering::Acquire } }
    macro_rules! access { ($t:ident) => {
        #[track_caller] unsafe fn load(p: *const $t, order: Ordering) -> $t { match order { Ordering::Relaxed => intrinsics::atomic_load::<$t, { AO::Relaxed }, false>(p), Ordering::Acquire => intrinsics::atomic_load::<$t, { AO::Acquire }, false>(p), Ordering::SeqCst => intrinsics::atomic_load::<$t, { AO::SeqCst }, false>(p), Ordering::Release => panic!("there is no such thing as a release load"), Ordering::AcqRel => panic!("there is no such thing as an acquire-release load") } }
        #[track_caller] unsafe fn store(p: *mut $t, v: $t, order: Ordering) { match order { Ordering::Relaxed => intrinsics::atomic_store::<$t, { AO::Relaxed }, false>(p, v), Ordering::Release => intrinsics::atomic_store::<$t, { AO::Release }, false>(p, v), Ordering::SeqCst => intrinsics::atomic_store::<$t, { AO::SeqCst }, false>(p, v), Ordering::Acquire => panic!("there is no such thing as an acquire store"), Ordering::AcqRel => panic!("there is no such thing as an acquire-release store") } }
    } }
    // `$v`: the type of the value, `$t` of the integer that stands for it. Changes are always sequentially consistent.
    macro_rules! common { ($v:ty, $t:ident) => {
        #[inline] pub const fn new(v: $v) -> Self { Self { v: UnsafeCell::new(v) } }
        #[inline] pub const unsafe fn from_ptr<'a>(ptr: *mut $v) -> &'a Self { &*(ptr as *mut Self) }
        #[inline] pub const fn as_ptr(&self) -> *mut $v { self.v.get() }
        #[inline] pub fn get_mut(&mut self) -> &mut $v { unsafe { &mut *self.v.get() } }
        #[inline] pub const fn into_inner(self) -> $v { unsafe { (&self as *const Self as *const $v).read() } }
        #[inline] #[track_caller] pub fn compare_exchange_weak(&self, current: $v, new: $v, success: Ordering, failure: Ordering) -> Result<$v, $v> { self.compare_exchange(current, new, success, failure) }
        #[inline] #[track_caller] pub fn compare_and_swap(&self, current: $v, new: $v, order: Ordering) -> $v { match self.compare_exchange(current, new, order, strongest(order)) { Ok(x) => x, Err(x) => x } }
        #[track_caller] pub fn fetch_update<F: FnMut($v) -> Option<$v>>(&self, set_order: Ordering, fetch_order: Ordering, f: F) -> Result<$v, $v> { let mut f = f; let mut prev = self.load(fetch_order); while let Some(next) = f(prev) { match self.compare_exchange_weak(prev, next, set_order, fetch_order) { Ok(x) => return Ok(x), Err(x) => prev = x } } Err(prev) }
        #[inline] #[track_caller] pub fn try_update<F: FnMut($v) -> Option<$v>>(&self, set_order: Ordering, fetch_order: Ordering, f: F) -> Result<$v, $v> { self.fetch_update(set_order, fetch_order, f) }
        #[track_caller] pub fn update<F: FnMut($v) -> $v>(&self, set_order: Ordering, fetch_order: Ordering, f: F) -> $v { let mut f = f; let mut prev = self.load(fetch_order); loop { match self.compare_exchange_weak(prev, f(prev), set_order, fetch_order) { Ok(x) => return x, Err(x) => prev = x } } }
    } }
    macro_rules! ints { ($($A:ident $t:ident $n:literal $i:ident $max:ident $min:ident)*) => { $(
        #[repr(C, align($n))] pub struct $A { v: UnsafeCell<$t> }
        mod $i { use super::*; access! { $t } pub(super) unsafe fn get(p: *const $t, order: Ordering) -> $t { load(p, order) } pub(super) unsafe fn put(p: *mut $t, v: $t, order: Ordering) { store(p, v, order) } }
        impl $A {
            common! { $t, $t }
            #[inline] #[track_caller] pub fn load(&self, order: Ordering) -> $t { unsafe { $i::get(self.v.get(), order) } }
            #[inline] #[track_caller] pub fn store(&self, val: $t, order: Ordering) { unsafe { $i::put(self.v.get(), val, order) } }
            #[inline] pub fn swap(&self, val: $t, order: Ordering) -> $t { unsafe { intrinsics::atomic_xchg::<$t, { AO::SeqCst }>(self.v.get(), val) } }
            #[inline] #[track_caller] pub fn compare_exchange(&self, current: $t, new: $t, success: Ordering, failure: Ordering) -> Result<$t, $t> { check(success, failure); let (x, ok) = unsafe { intrinsics::atomic_cxchg::<$t, { AO::SeqCst }, { AO::SeqCst }>(self.v.get(), current, new) }; if ok { Ok(x) } else { Err(x) } }
            #[inline] pub fn fetch_add(&self, val: $t, order: Ordering) -> $t { unsafe { intrinsics::atomic_xadd::<$t, $t, { AO::SeqCst }>(self.v.get(), val) } }
            #[inline] pub fn fetch_sub(&self, val: $t, order: Ordering) -> $t { unsafe { intrinsics::atomic_xadd::<$t, $t, { AO::SeqCst }>(self.v.get(), val.wrapping_neg()) } }
            #[inline] pub fn fetch_and(&self, val: $t, order: Ordering) -> $t { unsafe { intrinsics::atomic_and::<$t, $t, { AO::SeqCst }>(self.v.get(), val) } }
            #[inline] pub fn fetch_nand(&self, val: $t, order: Ordering) -> $t { unsafe { intrinsics::atomic_nand::<$t, $t, { AO::SeqCst }>(self.v.get(), val) } }
            #[inline] pub fn fetch_or(&self, val: $t, order: Ordering) -> $t { unsafe { intrinsics::atomic_or::<$t, $t, { AO::SeqCst }>(self.v.get(), val) } }
            #[inline] pub fn fetch_xor(&self, val: $t, order: Ordering) -> $t { unsafe { intrinsics::atomic_xor::<$t, $t, { AO::SeqCst }>(self.v.get(), val) } }
            #[inline] pub fn fetch_max(&self, val: $t, order: Ordering) -> $t { unsafe { intrinsics::$max::<$t, { AO::SeqCst }>(self.v.get(), val) } }
            #[inline] pub fn fetch_min(&self, val: $t, order: Ordering) -> $t { unsafe { intrinsics::$min::<$t, { AO::SeqCst }>(self.v.get(), val) } }
        }
        unsafe impl Sync for $A {} impl crate::panic::RefUnwindSafe for $A {}
        impl Default for $A { fn default() -> $A { $A::new(0) } } impl From<$t> for $A { fn from(v: $t) -> $A { $A::new(v) } } impl super::super::fmt::Debug for $A { fn fmt(&self, f: &mut super::super::fmt::Formatter<'_>) -> super::super::fmt::Result { super::super::fmt::Debug::fmt(&self.load(Ordering::Relaxed), f) } }
    )* } }
    ints! { AtomicI8 i8 1 i8_ atomic_max atomic_min AtomicU8 u8 1 u8_ atomic_umax atomic_umin AtomicI16 i16 2 i16_ atomic_max atomic_min AtomicU16 u16 2 u16_ atomic_umax atomic_umin
        AtomicI32 i32 4 i32_ atomic_max atomic_min AtomicU32 u32 4 u32_ atomic_umax atomic_umin AtomicI64 i64 8 i64_ atomic_max atomic_min AtomicU64 u64 8 u64_ atomic_umax atomic_umin }
    #[cfg(target_pointer_width = "64")] ints! { AtomicIsize isize 8 isize_ atomic_max atomic_min AtomicUsize usize 8 usize_ atomic_umax atomic_umin }
    #[cfg(target_pointer_width = "32")] ints! { AtomicIsize isize 4 isize_ atomic_max atomic_min AtomicUsize usize 4 usize_ atomic_umax atomic_umin }
    #[repr(C, align(1))] pub struct AtomicBool { v: UnsafeCell<bool> }
    impl AtomicBool {
        common! { bool, u8 }
        #[inline] fn int(&self) -> &AtomicU8 { unsafe { &*(self as *const AtomicBool as *const AtomicU8) } }
        #[inline] #[track_caller] pub fn load(&self, order: Ordering) -> bool { self.int().load(order) != 0 }
        #[inline] #[track_caller] pub fn store(&self, val: bool, order: Ordering) { self.int().store(val as u8, order) }
        #[inline] pub fn swap(&self, val: bool, order: Ordering) -> bool { self.int().swap(val as u8, order) != 0 }
        #[inline] #[track_caller] pub fn compare_exchange(&self, current: bool, new: bool, success: Ordering, failure: Ordering) -> Result<bool, bool> { match self.int().compare_exchange(current as u8, new as u8, success, failure) { Ok(x) => Ok(x != 0), Err(x) => Err(x != 0) } }
        #[inline] pub fn fetch_and(&self, val: bool, order: Ordering) -> bool { self.int().fetch_and(val as u8, order) != 0 }
        #[inline] pub fn fetch_nand(&self, val: bool, order: Ordering) -> bool { if val { self.fetch_xor(true, order) } else { self.swap(true, order) } }
        #[inline] pub fn fetch_or(&self, val: bool, order: Ordering) -> bool { self.int().fetch_or(val as u8, order) != 0 }
        #[inline] pub fn fetch_xor(&self, val: bool, order: Ordering) -> bool { self.int().fetch_xor(val as u8, order) != 0 }
        #[inline] pub fn fetch_not(&self, order: Ordering) -> bool { self.fetch_xor(true, order) }
    }
    unsafe impl Sync for AtomicBool {} impl crate::panic::RefUnwindSafe for AtomicBool {}
    impl Default for AtomicBool { fn default() -> AtomicBool { AtomicBool::new(false) } } impl From<bool> for AtomicBool { fn from(v: bool) -> AtomicBool { AtomicBool::new(v) } } impl super::super::fmt::Debug for AtomicBool { fn fmt(&self, f: &mut super::super::fmt::Formatter<'_>) -> super::super::fmt::Result { super::super::fmt::Debug::fmt(&self.load(Ordering::Relaxed), f) } }
    #[repr(transparent)] pub struct AtomicPtr<T> { v: UnsafeCell<*mut T> }
    impl<T> AtomicPtr<T> {
        common! { *mut T, usize }
        #[inline] fn int(&self) -> &AtomicUsize { unsafe { &*(self as *const AtomicPtr<T> as *const AtomicUsize) } }
        #[inline] pub const fn null() -> AtomicPtr<T> { AtomicPtr::new(0 as *mut T) }
        #[inline] #[track_caller] pub fn load(&self, order: Ordering) -> *mut T { self.int().load(order) as *mut T }
        #[inline] #[track_caller] pub fn store(&self, ptr: *mut T, order: Ordering) { self.int().store(ptr as usize, order) }
        #[inline] pub fn swap(&self, ptr: *mut T, order: Ordering) -> *mut T { self.int().swap(ptr as usize, order) as *mut T }
        #[inline] #[track_caller] pub fn compare_exchange(&self, current: *mut T, new: *mut T, success: Ordering, failure: Ordering) -> Result<*mut T, *mut T> { match self.int().compare_exchange(current as usize, new as usize, success, failure) { Ok(x) => Ok(x as *mut T), Err(x) => Err(x as *mut T) } }
        #[inline] pub fn fetch_byte_add(&self, val: usize, order: Ordering) -> *mut T { self.int().fetch_add(val, order) as *mut T }
        #[inline] pub fn fetch_byte_sub(&self, val: usize, order: Ordering) -> *mut T { self.int().fetch_sub(val, order) as *mut T }
        #[inline] pub fn fetch_ptr_add(&self, val: usize, order: Ordering) -> *mut T { self.fetch_byte_add(val.wrapping_mul(super::super::mem::size_of::<T>()), order) }
        #[inline] pub fn fetch_ptr_sub(&self, val: usize, order: Ordering) -> *mut T { self.fetch_byte_sub(val.wrapping_mul(super::super::mem::size_of::<T>()), order) }
        #[inline] pub fn fetch_or(&self, val: usize, order: Ordering) -> *mut T { self.int().fetch_or(val, order) as *mut T }
        #[inline] pub fn fetch_and(&self, val: usize, order: Ordering) -> *mut T { self.int().fetch_and(val, order) as *mut T }
        #[inline] pub fn fetch_xor(&self, val: usize, order: Ordering) -> *mut T { self.int().fetch_xor(val, order) as *mut T }
    }
    unsafe impl<T> Send for AtomicPtr<T> {} unsafe impl<T> Sync for AtomicPtr<T> {} impl<T> crate::panic::RefUnwindSafe for AtomicPtr<T> {}
    impl<T> Default for AtomicPtr<T> { fn default() -> AtomicPtr<T> { AtomicPtr::null() } } impl<T> From<*mut T> for AtomicPtr<T> { fn from(p: *mut T) -> AtomicPtr<T> { AtomicPtr::new(p) } } impl<T> super::super::fmt::Debug for AtomicPtr<T> { fn fmt(&self, f: &mut super::super::fmt::Formatter<'_>) -> super::super::fmt::Result { super::super::fmt::Debug::fmt(&self.load(Ordering::Relaxed), f) } }
} }
mod tuple {
    use super::{cmp::Ordering::{self, Equal}, default::Default, fmt::Debug, hash::{Hash, Hasher}};
    macro_rules! tuples {
        ([$($done:tt)*]) => {};
        ([$($T:ident $i:tt)*] $U:ident $j:tt $($rest:tt)*) => { tuples! { @ $($T $i)* $U $j } tuples! { [$($T $i)* $U $j] $($rest)* } };
        (@ $($T:ident $i:tt)*) => {
            impl<$($T: PartialEq),*> PartialEq for ($($T,)*) { #[inline] fn eq(&self, o: &Self) -> bool { $(self.$i == o.$i)&&* } #[inline] fn ne(&self, o: &Self) -> bool { $(self.$i != o.$i)||* } }
            impl<$($T: Eq),*> Eq for ($($T,)*) {}
            impl<$($T: PartialOrd),*> PartialOrd for ($($T,)*) { #[inline] fn partial_cmp(&self, o: &Self) -> Option<Ordering> { $(match self.$i.partial_cmp(&o.$i) { Some(Equal) => {} x => return x })* Some(Equal) } }
            impl<$($T: Ord),*> Ord for ($($T,)*) { #[inline] fn cmp(&self, o: &Self) -> Ordering { $(match self.$i.cmp(&o.$i) { Equal => {} x => return x })* Equal } }
            impl<$($T: Default),*> Default for ($($T,)*) { #[inline] fn default() -> Self { ($($T::default(),)*) } }
            impl<$($T: Hash),*> Hash for ($($T,)*) { #[inline] fn hash<S: Hasher>(&self, state: &mut S) { $( self.$i.hash(state); )* } }
        }
    }
    tuples! { [] A 0 B 1 C 2 D 3 E 4 F 5 G 6 H 7 I 8 J 9 K 10 L 11 }
}
// The one of a crate is that of its edition.
pub mod any {
    pub const fn type_name<T: ?Sized>() -> &'static str { super::intrinsics::type_name::<T>() }
    pub const fn type_name_of_val<T: ?Sized>(_val: &T) -> &'static str { type_name::<T>() }
    /// The place of the type's name: each type has its own, also when two are written the same.
    #[derive(Clone, Copy, Eq, PartialOrd, Ord)] pub struct TypeId { data: [*const (); 16 / super::mem::size_of::<*const ()>()] }
    unsafe impl Send for TypeId {} unsafe impl Sync for TypeId {}
    impl PartialEq for TypeId { #[inline] fn eq(&self, other: &Self) -> bool { self.data[0] as usize == other.data[0] as usize } }
    impl TypeId { pub const fn of<T: ?Sized + 'static>() -> TypeId { TypeId { data: [type_name::<T>() as *const str as *const (); 16 / super::mem::size_of::<*const ()>()] } } }
    impl super::hash::Hash for TypeId { fn hash<H: super::hash::Hasher>(&self, state: &mut H) { state.write_u64(self.data[0] as usize as u64); } }
    impl super::fmt::Debug for TypeId { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { write!(f, "TypeId({:#034x})", self.data[0] as usize as u128) } }
    pub trait Any: 'static { fn type_id(&self) -> TypeId; }
    impl<T: 'static + ?Sized> Any for T { fn type_id(&self) -> TypeId { TypeId::of::<T>() } }
    macro_rules! any { ($($t:ty),*) => { $(
        impl super::fmt::Debug for $t { fn fmt(&self, f: &mut super::fmt::Formatter<'_>) -> super::fmt::Result { f.debug_struct("Any").finish_non_exhaustive() } }
        impl $t {
            #[inline] pub fn is<T: Any>(&self) -> bool { TypeId::of::<T>() == self.type_id() }
            #[inline] pub fn downcast_ref<T: Any>(&self) -> Option<&T> { if self.is::<T>() { unsafe { Some(&*(self as *const $t as *const T)) } } else { None } }
            #[inline] pub fn downcast_mut<T: Any>(&mut self) -> Option<&mut T> { if self.is::<T>() { unsafe { Some(&mut *(self as *mut $t as *mut T)) } } else { None } }
            #[inline] pub unsafe fn downcast_unchecked_ref<T: Any>(&self) -> &T { unsafe { &*(self as *const $t as *const T) } }
            #[inline] pub unsafe fn downcast_unchecked_mut<T: Any>(&mut self) -> &mut T { unsafe { &mut *(self as *mut $t as *mut T) } }
        }
    )* } }
    any! { dyn Any, dyn Any + Send, dyn Any + Send + Sync }
}
// Of `std`.
/// As there is one thread, nothing waits here: who comes while the fn runs has called from it. With threads, `RUNNING` is to be waited for (as in std's sys/sync/once/futex.rs).
mod once {
    use crate::{fmt, sync::atomic::{AtomicU8, Ordering::{Acquire, Relaxed, Release}}};
    const NEW: u8 = 0; const RUNNING: u8 = 1; const DONE: u8 = 2;
    pub struct Once { state: AtomicU8 }
    pub struct OnceState { _p: () }
    impl Once {
        #[inline] pub const fn new() -> Once { Once { state: AtomicU8::new(NEW) } }
        #[inline] #[track_caller] pub fn call_once<F: FnOnce()>(&self, f: F) { if !self.is_completed() { self.run(|_| f()); } }
        // A panic ends the program, so none is ever poisoned.
        #[inline] #[track_caller] pub fn call_once_force<F: FnOnce(&OnceState)>(&self, f: F) { if !self.is_completed() { self.run(f); } }
        #[inline] pub fn is_completed(&self) -> bool { self.state.load(Acquire) == DONE }
        #[cold] #[track_caller] fn run<F: FnOnce(&OnceState)>(&self, f: F) {
            if self.state.compare_exchange(NEW, RUNNING, Acquire, Relaxed).is_err() { panic!("one-time initialization may not be performed recursively"); }
            f(&OnceState { _p: () });
            self.state.store(DONE, Release);
        }
        #[track_caller] pub fn wait(&self) { if !self.is_completed() { panic!("no other thread can complete this"); } }
        pub fn wait_force(&self) { self.wait() }
    }
    impl OnceState { #[inline] pub fn is_poisoned(&self) -> bool { false } }
    impl fmt::Debug for Once { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.debug_struct("Once").finish_non_exhaustive() } }
    impl fmt::Debug for OnceState { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.debug_struct("OnceState").field("poisoned", &false).finish() } }
}
/// Only the main thread, which is number 1. With threads, `current` has to look in memory of the thread, and `Thread` to hold an `Arc`.
pub mod thread {
    use crate::{fmt, num::NonZero};
    #[derive(Eq, PartialEq, Clone, Copy, Hash, Debug)] pub struct ThreadId(NonZero<u64>);
    #[derive(Clone)] pub struct Thread { id: ThreadId }
    pub fn panicking() -> bool { crate::unwind_::panicking() }
    #[must_use] pub fn current() -> Thread { Thread { id: ThreadId(NonZero::<u64>::MIN) } }
    impl Thread { #[must_use] pub fn id(&self) -> ThreadId { self.id } #[must_use] pub fn name(&self) -> Option<&str> { Some("main") } }
    impl fmt::Debug for Thread { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.debug_struct("Thread").field("id", &self.id()).field("name", &self.name()).finish_non_exhaustive() } }
}
pub mod process {
    #[cfg(any(unix, target_os = "wasi"))] mod sys { unsafe extern "C" { pub fn exit(code: i32) -> !; } }
    #[cfg(unix)] mod c { unsafe extern "C" { pub fn abort() -> !; pub fn signal(n: i32, f: usize) -> usize; pub fn fcntl(fd: i32, what: i32, ...) -> i32; pub fn open(path: *const i8, how: i32, ...) -> i32; } }
    pub fn exit(code: i32) -> ! { #[cfg(any(unix, target_os = "wasi"))] unsafe { sys::exit(code) } #[cfg(not(any(unix, target_os = "wasi")))] panic!() }
    pub fn abort() -> ! { #[cfg(unix)] unsafe { c::abort() } #[cfg(not(unix))] panic!() }
    /// What comes before `main`: a pipe that nobody reads is an error for who writes to it, not a signal. Files 0 to 2 are open, or the next file that the
    /// program opens would get what it prints. A stack that overflows says so.
    #[cfg(unix)] pub(crate) fn __program_begin() {
        unsafe {
            let mut fd = 0;
            while fd < 3 { if c::fcntl(fd, 1 /* F_GETFD */) < 0 && c::open(c"/dev/null".as_ptr(), 2 /* O_RDWR */) < 0 { overflow::abort(); } fd = fd.wrapping_add(1); }
            c::signal(13, 1);
        }
        overflow::watch();
    }
    /// After std's sys/pal/unix/stack_overflow, with less to do at the start: only when there is a signal the handler looks where the stack ends.
    /// Nothing in here can panic, or every program would have the code for that.
    #[cfg(unix)]
    pub(crate) mod overflow {
        use super::c;
        const LINUX: bool = cfg!(target_os = "linux");
        // libc's structs, as far as we need them.
        #[cfg(target_os = "linux")] #[repr(C)] struct Action { f: usize, mask: [u64; 16], flags: i32, restorer: usize }
        #[cfg(target_vendor = "apple")] #[repr(C)] struct Action { f: usize, mask: u32, flags: i32 }
        #[cfg(target_os = "freebsd")] #[repr(C)] struct Action { f: usize, flags: i32, mask: [u32; 4] }
        #[cfg(target_os = "linux")] #[repr(C)] struct Stack { at: *mut u8, flags: i32, size: usize }
        #[cfg(not(target_os = "linux"))] #[repr(C)] struct Stack { at: *mut u8, size: usize, flags: i32 }
        unsafe extern "C" {
            // Without `!`: what comes behind such a call can panic.
            pub fn abort();
            fn write(fd: i32, p: *const u8, n: usize) -> isize;
            fn sigaltstack(new: *const Stack, old: *mut Stack) -> i32;
            fn sigaction(n: i32, new: *const Action, old: *mut Action) -> i32;
        }
        /// SA_SIGINFO and SA_ONSTACK.
        const FLAGS: i32 = if LINUX { 0x0800_0004 } else { 0x41 };
        /// The handler's own stack, for the other one is full.
        static mut SPARE: [u8; SPACE] = [0; SPACE];
        const SPACE: usize = 0x8000;
        pub fn watch() {
            unsafe {
                sigaltstack(&Stack { at: &raw mut SPARE as *mut u8, size: SPACE, flags: 0 }, 0 as *mut Stack);
            }
            catch(11); catch(if LINUX { 7 } else { 10 });
        }
        fn catch(n: i32) {
            let mut old = action(0);
            unsafe {
                sigaction(n, &action(fault as extern "C" fn(i32, *const usize, *mut u8) as usize), &mut old);
                // Who started us wants it to be ignored.
                if old.f != 0 { sigaction(n, &old, 0 as *mut Action); }
            }
        }
        #[cfg(target_os = "linux")] fn action(f: usize) -> Action { Action { f, mask: [0; 16], flags: FLAGS, restorer: 0 } }
        #[cfg(target_vendor = "apple")] fn action(f: usize) -> Action { Action { f, mask: 0, flags: FLAGS } }
        #[cfg(target_os = "freebsd")] fn action(f: usize) -> Action { Action { f, flags: FLAGS, mask: [0; 4] } }
        /// Any other fault comes again when this returns, and is then what it would have been without us.
        extern "C" fn fault(n: i32, info: *const usize, _: *mut u8) {
            unsafe {
                let (at, low) = (*info.add(if LINUX { 2 } else { 3 }), lowest());
                // Nothing else lies in the 1 MB below: a large frame may skip the first page. FreeBSD's guard page is the last one of the stack.
                if low != 0 && at < low.wrapping_add(if cfg!(target_os = "freebsd") { 4096 } else { 0 }) && at >= low.wrapping_sub(0x10_0000) {
                    let text = "\nthread 'main' has overflowed its stack\nfatal runtime error: stack overflow, aborting\n";
                    write(2, text.as_ptr(), text.len());
                    abort();
                }
                sigaction(n, &action(0), 0 as *mut Action);
            }
        }
        /// Where main's stack ends, or 0.
        #[cfg(target_vendor = "apple")]
        fn lowest() -> usize {
            unsafe extern "C" { fn pthread_self() -> usize; fn pthread_get_stackaddr_np(t: usize) -> usize; fn pthread_get_stacksize_np(t: usize) -> usize; }
            unsafe { let t = pthread_self(); pthread_get_stackaddr_np(t).wrapping_sub(pthread_get_stacksize_np(t)) }
        }
        /// The number at the start of the line that ends in `[stack]`. libc would tell too, but it allocates, and the fault may have been in there.
        #[cfg(target_os = "linux")]
        fn lowest() -> usize {
            unsafe extern "C" { fn read(fd: i32, p: *mut u8, n: usize) -> isize; }
            let fd = unsafe { c::open(c"/proc/self/maps".as_ptr(), 0) };
            let (mut buf, mut low, mut number, mut last) = ([0u8; 1024], 0, true, 0u64);
            loop {
                let n = unsafe { read(fd, &raw mut buf as *mut u8, 1024) };
                if n <= 0 { return 0; }
                let (mut p, end) = (&raw const buf as *const u8, unsafe { (&raw const buf as *const u8).add(n as usize) });
                while p != end {
                    let b = unsafe { *p };
                    match b {
                        b'\n' if last << 8 == u64::from_be_bytes(*b"[stack]\0") => return low,
                        b'\n' => (low, number) = (0, true),
                        b'-' => number = false,
                        _ if number => low = low << 4 | (if b > b'9' { b.wrapping_sub(b'a' - 10) } else { b.wrapping_sub(b'0') }) as usize,
                        _ => {}
                    }
                    last = last << 8 | b as u64;
                    p = unsafe { p.add(1) };
                }
            }
        }
        #[cfg(target_os = "freebsd")]
        fn lowest() -> usize {
            unsafe extern "C" { fn getrlimit(n: i32, r: *mut [usize; 2]) -> i32; fn sysctlbyname(n: *const i8, p: *mut usize, len: *mut usize, new: *const u8, size: usize) -> i32; }
            let (mut top, mut limit) = (0, [0; 2]);
            if unsafe { sysctlbyname(c"kern.usrstack".as_ptr(), &mut top, &mut 8, 0 as *const u8, 0) != 0 || getrlimit(3, &mut limit) != 0 } || limit[0] > top { return 0; }
            top.wrapping_sub(limit[0])
        }
    }
    #[lang = "ExitCode"] #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)] pub struct ExitCode(u8);
    impl ExitCode {
        pub const SUCCESS: ExitCode = ExitCode(0); pub const FAILURE: ExitCode = ExitCode(1);
        /// What is left to do after a `main` with a result.
        pub(crate) fn code(self) -> i32 { self.0 as i32 }
        fn end<T: Termination>(x: T) { let c = x.report(); if c.0 != 0 { exit(c.0 as i32) } }
    }
    impl From<u8> for ExitCode { fn from(code: u8) -> Self { ExitCode(code) } }
    #[lang = "termination"] pub trait Termination { fn report(self) -> ExitCode; }
    impl Termination for () { fn report(self) -> ExitCode { ExitCode::SUCCESS } }
    impl Termination for ! { fn report(self) -> ExitCode { self } }
    impl Termination for ExitCode { fn report(self) -> ExitCode { self } }
    impl<T: Termination, E: super::fmt::Debug> Termination for Result<T, E> { fn report(self) -> ExitCode { match self { Ok(val) => val.report(), Err(err) => { super::stdio::tell(format_args!("Error: {err:?}\n")); ExitCode::FAILURE } } } }
}
// What `print!` and `eprint!` call, until there is `std::io`: standard output is line buffered, also if it is a pipe, and standard error is not buffered.
#[doc(hidden)]
pub mod stdio {
    use super::fmt::{self, Arguments, Write};
    #[cfg(any(unix, target_os = "wasi"))]
    mod sys {
        unsafe extern "C" { fn write(fd: i32, p: *const u8, n: usize) -> isize; fn __cxa_atexit(f: extern "C" fn(*mut u8), p: *mut u8, d: *mut u8) -> i32; }
        #[cfg(unix)] unsafe extern "C" { #[cfg_attr(target_os = "linux", link_name = "__errno_location")] #[cfg_attr(any(target_vendor = "apple", target_os = "freebsd"), link_name = "__error")] fn errno() -> *mut i32; fn strerror(n: i32) -> *const u8; }
        /// Why `put` could not write, or 0.
        static mut WHY: i32 = 0;
        /// Nothing if it was not the system that failed.
        #[cfg(unix)] pub fn why() -> Option<(&'static str, i32)> { unsafe { if WHY == 0 { return None; } let p = strerror(WHY); let mut n = 0; while *p.add(n) != 0 { n += 1; } Some((super::super::str::from_utf8_unchecked(super::super::slice::from_raw_parts(p, n)), WHY)) } }
        /// All of it, or false. Who has closed the file wants nothing of it.
        pub fn put(fd: i32, mut s: &[u8]) -> bool {
            while !s.is_empty() {
                let n = unsafe { write(fd, s.as_ptr(), if s.len() < 0x7fff_f000 { s.len() } else { 0x7fff_f000 }) };
                if n > 0 { s = &s[n as usize..]; continue; }
                #[cfg(unix)] if n < 0 { match unsafe { *errno() } { 4 => continue, 9 => return true, e => unsafe { WHY = e; } } }
                return false;
            }
            true
        }
        /// `f` is to run at the end of the program: when `main` returns or something calls `exit`.
        pub fn at_exit(f: extern "C" fn(*mut u8)) { unsafe { __cxa_atexit(f, 0 as *mut u8, 0 as *mut u8); } }
    }
    #[cfg(not(any(unix, target_os = "wasi")))]
    mod sys { pub fn put(_: i32, _: &[u8]) -> bool { true } pub fn at_exit(_: extern "C" fn(*mut u8)) {} }

    /// Once there are threads, it needs a lock.
    struct Stdout { n: usize, /* 2: nothing is kept back */ open: u8, buf: [u8; 1024] }
    static mut OUT: Stdout = Stdout { n: 0, open: 0, buf: [0; 1024] };
    impl Stdout {
        fn flush(&mut self) -> bool { let n = self.n; self.n = 0; n == 0 || sys::put(1, &self.buf[..n]) }
        fn push(&mut self, s: &[u8]) -> bool {
            if s.len() > 1024 - self.n && !self.flush() { return false; }
            if s.len() >= 1024 { return sys::put(1, s); }
            self.buf[self.n..self.n + s.len()].copy_from_slice(s);
            self.n += s.len();
            true
        }
        /// Up to the last line feed in `s` it is written.
        fn put(&mut self, s: &[u8]) -> bool {
            if self.open != 1 { if self.open == 2 { return sys::put(1, s); } self.open = 1; sys::at_exit(end); }
            let mut i = s.len();
            while i > 0 && s[i - 1] != b'\n' { i -= 1; }
            if i == 0 { return (self.n == 0 || self.buf[self.n - 1] != b'\n' || self.flush()) && self.push(s); }
            if self.n == 0 { sys::put(1, &s[..i]) && self.push(&s[i..]) } else { self.push(&s[..i]) && self.flush() && self.push(&s[i..]) }
        }
    }
    extern "C" fn end(_: *mut u8) { flush(); }
    pub(crate) fn at_once() { unsafe { (*&raw mut OUT).open = 2; } }
    pub(crate) fn flush() { unsafe { (*&raw mut OUT).flush(); } }
    pub(crate) fn raw(fd: i32, s: &[u8]) { sys::put(fd, s); }
    struct Out;
    struct Err;
    impl Write for Out { fn write_str(&mut self, s: &str) -> fmt::Result { unsafe { let o = &raw mut OUT; if (*o).put(s.as_bytes()) { Ok(()) } else { Result::Err(fmt::Error) } } } }
    impl Write for Err { fn write_str(&mut self, s: &str) -> fmt::Result { if sys::put(2, s.as_bytes()) { Ok(()) } else { Result::Err(fmt::Error) } } }
    #[cold]
    fn failed(to: &str) -> ! {
        #[cfg(unix)] if let Some((why, n)) = sys::why() { panic!("failed printing to {to}: {why} (os error {n})"); }
        #[cfg(target_os = "wasi")] if true { panic!("failed printing to {to}"); }
        panic!("a formatting trait implementation returned an error when the underlying stream did not")
    }
    pub fn _print(args: Arguments<'_>) { if fmt::write(&mut Out, args).is_err() { failed("stdout"); } }
    /// The text of a panic: that nobody reads it changes nothing.
    pub(crate) fn tell(args: Arguments<'_>) { let _ = fmt::write(&mut Err, args); }
    pub fn _eprint(args: Arguments<'_>) { if fmt::write(&mut Err, args).is_err() { failed("stderr"); } }
}
pub mod prelude {
    pub mod v1 {
        pub use crate::{borrow::ToOwned, boxed::Box, string::{String, ToString}, vec::Vec};
        pub use crate::cmp::{Eq, Ord, PartialEq, PartialOrd};
        pub use crate::convert::{AsMut, AsRef, From, Into};
        pub use crate::default::Default;
        pub use crate::marker::{Copy, Send, Sized, Sync, Unpin};
        pub use crate::clone::Clone;
        pub use crate::ops::{AsyncFn, AsyncFnMut, AsyncFnOnce, Drop, Fn, FnMut, FnOnce};
        pub use crate::iter::{DoubleEndedIterator, ExactSizeIterator, Extend, IntoIterator, Iterator};
        pub use crate::option::Option::{self, None, Some};
        pub use crate::result::Result::{self, Err, Ok};
        pub use crate::mem::{align_of, align_of_val, drop, size_of, size_of_val};
    }
    pub mod rust_2015 { pub use super::v1::*; }
    pub mod rust_2018 { pub use super::v1::*; }
    pub mod rust_2021 { pub use super::v1::*; pub use crate::convert::{TryFrom, TryInto}; pub use crate::iter::FromIterator; }
    pub mod rust_2024 { pub use super::v1::*; pub use crate::convert::{TryFrom, TryInto}; pub use crate::iter::FromIterator; }
}
/// Only of the `std` that we stand for.
pub mod os { pub mod raw { pub use crate::ffi::{c_char, c_double, c_float, c_int, c_long, c_longlong, c_schar, c_short, c_uchar, c_uint, c_ulong, c_ulonglong, c_ushort, c_void}; } }
/// The names of C's types; `char` is signed on all our targets.
pub mod ffi {
    #[repr(u8)] pub enum c_void { #[doc(hidden)] __variant1, #[doc(hidden)] __variant2 }
    pub type c_char = i8; pub type c_schar = i8; pub type c_uchar = u8; pub type c_short = i16; pub type c_ushort = u16; pub type c_int = i32; pub type c_uint = u32;
    #[cfg(target_pointer_width = "64")] pub type c_long = i64; #[cfg(target_pointer_width = "64")] pub type c_ulong = u64;
    #[cfg(target_pointer_width = "32")] pub type c_long = i32; #[cfg(target_pointer_width = "32")] pub type c_ulong = u32;
    pub type c_longlong = i64; pub type c_ulonglong = u64; pub type c_float = f32; pub type c_double = f64;
    pub use crate::c_str_ as c_str; pub use self::c_str::{CStr, FromBytesUntilNulError, FromBytesWithNulError};
    impl crate::fmt::Debug for c_void { fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result { f.debug_struct("c_void").finish() } }
}
