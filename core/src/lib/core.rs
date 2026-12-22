// Our own small core: a stand-in for Rust's until that can be compiled (docs/design/core.md). Names, signatures and `lang` names are those of the
// real one, so that the compiler knows nothing that is true of this one only. Compiled on demand: what a program does not use costs reading only.
pub mod ops {
    macro_rules! binary { ($($l:literal $L:literal $T:ident $f:ident $A:ident $g:ident $o:tt $p:tt [$($t:ty)*])*) => { $(
        #[lang = $l] pub trait $T<Rhs = Self> { type Output; fn $f(self, rhs: Rhs) -> Self::Output; }
        #[lang = $L] pub trait $A<Rhs = Self> { fn $g(&mut self, rhs: Rhs); }
        $(
            impl $T for $t { type Output = $t; #[inline] fn $f(self, rhs: $t) -> $t { self $o rhs } }
            impl $T<&$t> for $t { type Output = $t; #[inline] fn $f(self, rhs: &$t) -> $t { self $o *rhs } }
            impl $T<$t> for &$t { type Output = $t; #[inline] fn $f(self, rhs: $t) -> $t { *self $o rhs } }
            impl $T<&$t> for &$t { type Output = $t; #[inline] fn $f(self, rhs: &$t) -> $t { *self $o *rhs } }
            impl $A for $t { #[inline] fn $g(&mut self, rhs: $t) { *self $p rhs } }
            impl $A<&$t> for $t { #[inline] fn $g(&mut self, rhs: &$t) { *self $p *rhs } }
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
        "shl" "shl_assign" Shl shl ShlAssign shl_assign << <<= [i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize]
        "shr" "shr_assign" Shr shr ShrAssign shr_assign >> >>= [i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize]
    }
    // Their methods are not there yet: calls are made by the compiler.
    #[lang = "fn_once"] pub trait FnOnce<Args> { type Output; }
    #[lang = "fn_mut"] pub trait FnMut<Args>: FnOnce<Args> {}
    #[lang = "fn"] pub trait Fn<Args>: FnMut<Args> {}
    #[lang = "drop"] pub trait Drop { fn drop(&mut self); }
    #[lang = "neg"] pub trait Neg { type Output; fn neg(self) -> Self::Output; }
    #[lang = "not"] pub trait Not { type Output; fn not(self) -> Self::Output; }
    macro_rules! unary { ($($T:ident $f:ident $o:tt [$($t:ty)*])*) => { $($(
        impl $T for $t { type Output = $t; #[inline] fn $f(self) -> $t { $o self } }
        impl $T for &$t { type Output = $t; #[inline] fn $f(self) -> $t { $o *self } } )*)* } }
    unary! { Neg neg - [i8 i16 i32 i64 i128 isize f32 f64] Not not ! [bool i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize] }

    #[lang = "index"] pub trait Index<Idx> { type Output: ?Sized; fn index(&self, index: Idx) -> &Self::Output; }
    #[lang = "index_mut"] pub trait IndexMut<Idx>: Index<Idx> { fn index_mut(&mut self, index: Idx) -> &mut Self::Output; }
    // The compiler knows `a[i]` and `a[i..j]`. These are for ranges that are values.
    macro_rules! index { ($($t:ty, $r:ident => $i:expr;)*) => { $(
        impl<T> Index<$t> for [T] { type Output = [T]; #[inline] fn index(&self, $r: $t) -> &[T] { &self[$i] } }
        impl<T> IndexMut<$t> for [T] { #[inline] fn index_mut(&mut self, $r: $t) -> &mut [T] { &mut self[$i] } }
    )* } }
    index! { Range<usize>, r => r.start..r.end; RangeTo<usize>, r => ..r.end; RangeFrom<usize>, r => r.start..; RangeInclusive<usize>, r => r.start + r.exhausted as usize..=r.end; RangeToInclusive<usize>, r => ..=r.end; RangeFull, _r => ..; }
    #[lang = "deref"] pub trait Deref { type Target: ?Sized; fn deref(&self) -> &Self::Target; }
    #[lang = "deref_mut"] pub trait DerefMut: Deref { fn deref_mut(&mut self) -> &mut Self::Target; }
    impl<T: ?Sized> Deref for &T { type Target = T; #[inline] fn deref(&self) -> &T { *self } }
    impl<T: ?Sized> Deref for &mut T { type Target = T; #[inline] fn deref(&self) -> &T { *self } }
    impl<T: ?Sized> DerefMut for &mut T { #[inline] fn deref_mut(&mut self) -> &mut T { *self } }

    #[lang = "RangeFull"] #[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)] pub struct RangeFull;
    #[lang = "Range"] #[derive(Debug, Clone, PartialEq, Eq, Hash)] pub struct Range<Idx> { pub start: Idx, pub end: Idx }
    #[lang = "RangeFrom"] #[derive(Debug, Clone, PartialEq, Eq, Hash)] pub struct RangeFrom<Idx> { pub start: Idx }
    #[lang = "RangeTo"] #[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)] pub struct RangeTo<Idx> { pub end: Idx }
    #[lang = "RangeInclusive"] #[derive(Debug, Clone, PartialEq, Eq, Hash)] pub struct RangeInclusive<Idx> { pub start: Idx, pub end: Idx, pub exhausted: bool }
    #[lang = "RangeToInclusive"] #[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)] pub struct RangeToInclusive<Idx> { pub end: Idx }
    impl<Idx: PartialOrd> Range<Idx> {
        pub fn contains(&self, x: &Idx) -> bool { self.start <= *x && *x < self.end }
        pub fn is_empty(&self) -> bool { !(self.start < self.end) }
    }
    impl<Idx> RangeInclusive<Idx> { pub fn new(start: Idx, end: Idx) -> Self { RangeInclusive { start, end, exhausted: false } } pub fn start(&self) -> &Idx { &self.start } pub fn end(&self) -> &Idx { &self.end } }
    impl<Idx: PartialOrd> RangeInclusive<Idx> { pub fn contains(&self, x: &Idx) -> bool { self.start <= *x && *x <= self.end } }
}
pub mod cmp {
    use self::Ordering::*;
    #[lang = "partial_eq"] pub trait PartialEq<Rhs: ?Sized = Self> { fn eq(&self, other: &Rhs) -> bool; #[inline] fn ne(&self, other: &Rhs) -> bool { !self.eq(other) } }
    #[lang = "eq"] pub trait Eq: PartialEq {}
    #[lang = "Ordering"] #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] #[repr(i8)] pub enum Ordering { Less = -1, Equal = 0, Greater = 1 }
    impl Ordering {
        #[inline] pub fn reverse(self) -> Ordering { match self { Less => Greater, Equal => Equal, Greater => Less } }
        #[inline] pub fn then(self, o: Ordering) -> Ordering { match self { Equal => o, _ => self } }
        #[inline] pub fn then_with<F: FnOnce() -> Ordering>(self, f: F) -> Ordering { match self { Equal => f(), _ => self } }
        #[inline] pub fn is_eq(self) -> bool { self as i8 == 0 } #[inline] pub fn is_ne(self) -> bool { self as i8 != 0 }
        #[inline] pub fn is_lt(self) -> bool { (self as i8) < 0 } #[inline] pub fn is_gt(self) -> bool { self as i8 > 0 }
        #[inline] pub fn is_le(self) -> bool { self as i8 <= 0 } #[inline] pub fn is_ge(self) -> bool { self as i8 >= 0 }
    }
    #[lang = "partial_ord"] pub trait PartialOrd<Rhs: ?Sized = Self>: PartialEq<Rhs> {
        fn partial_cmp(&self, other: &Rhs) -> Option<Ordering>;
        #[inline] fn lt(&self, other: &Rhs) -> bool { match self.partial_cmp(other) { Some(Less) => true, _ => false } }
        #[inline] fn le(&self, other: &Rhs) -> bool { match self.partial_cmp(other) { Some(Less | Equal) => true, _ => false } }
        #[inline] fn gt(&self, other: &Rhs) -> bool { match self.partial_cmp(other) { Some(Greater) => true, _ => false } }
        #[inline] fn ge(&self, other: &Rhs) -> bool { match self.partial_cmp(other) { Some(Greater | Equal) => true, _ => false } }
    }
    #[lang = "Ord"] pub trait Ord: Eq + PartialOrd {
        fn cmp(&self, other: &Self) -> Ordering;
        #[inline] fn max(self, other: Self) -> Self where Self: Sized { match self.cmp(&other) { Greater => self, _ => other } }
        #[inline] fn min(self, other: Self) -> Self where Self: Sized { match self.cmp(&other) { Greater => other, _ => self } }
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
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] pub struct Reverse<T>(pub T);
    impl<T: PartialOrd> PartialOrd for Reverse<T> { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { o.0.partial_cmp(&self.0) } }
    impl<T: Ord> Ord for Reverse<T> { fn cmp(&self, o: &Self) -> Ordering { o.0.cmp(&self.0) } }
}
pub mod convert {
    #[lang = "From"] pub trait From<T> { fn from(value: T) -> Self; }
    pub trait Into<T> { fn into(self) -> T; }
    pub trait AsRef<T: ?Sized> { fn as_ref(&self) -> &T; }
    pub trait AsMut<T: ?Sized> { fn as_mut(&mut self) -> &mut T; }
    impl<T: ?Sized + AsRef<U>, U: ?Sized> AsRef<U> for &T { #[inline] fn as_ref(&self) -> &U { <T as AsRef<U>>::as_ref(*self) } }
    impl<T: ?Sized + AsRef<U>, U: ?Sized> AsRef<U> for &mut T { #[inline] fn as_ref(&self) -> &U { <T as AsRef<U>>::as_ref(*self) } }
    impl<T: ?Sized + AsMut<U>, U: ?Sized> AsMut<U> for &mut T { #[inline] fn as_mut(&mut self) -> &mut U { (*self).as_mut() } }
    impl<T> AsRef<[T]> for [T] { #[inline(always)] fn as_ref(&self) -> &[T] { self } }
    impl<T> AsMut<[T]> for [T] { #[inline(always)] fn as_mut(&mut self) -> &mut [T] { self } }
    impl AsRef<str> for str { #[inline(always)] fn as_ref(&self) -> &str { self } }
    impl AsMut<str> for str { #[inline(always)] fn as_mut(&mut self) -> &mut str { self } }
    impl AsRef<[u8]> for str { #[inline] fn as_ref(&self) -> &[u8] { self.as_bytes() } }
    impl<T, const N: usize> AsRef<[T]> for [T; N] { #[inline] fn as_ref(&self) -> &[T] { self } }
    impl<T, const N: usize> AsMut<[T]> for [T; N] { #[inline] fn as_mut(&mut self) -> &mut [T] { self } }
    impl<T> From<T> for T { #[inline] fn from(t: T) -> T { t } }
    impl<T, U: From<T>> Into<U> for T { #[inline] fn into(self) -> U { U::from(self) } }
    pub trait TryFrom<T>: Sized { type Error; fn try_from(value: T) -> Result<Self, Self::Error>; }
    pub trait TryInto<T>: Sized { type Error; fn try_into(self) -> Result<T, Self::Error>; }
    impl<T, U: TryFrom<T>> TryInto<U> for T { type Error = U::Error; #[inline] fn try_into(self) -> Result<U, U::Error> { U::try_from(self) } }
    impl<T, U: Into<T>> TryFrom<U> for T { type Error = Infallible; #[inline] fn try_from(value: U) -> Result<T, Infallible> { Ok(U::into(value)) } }
    #[derive(Copy, Debug)] pub enum Infallible {}
    impl Clone for Infallible { fn clone(&self) -> Infallible { match *self {} } }
    impl PartialEq for Infallible { fn eq(&self, _: &Infallible) -> bool { match *self {} } } impl Eq for Infallible {}
    impl PartialOrd for Infallible { fn partial_cmp(&self, _: &Self) -> Option<super::cmp::Ordering> { match *self {} } }
    impl Ord for Infallible { fn cmp(&self, _: &Self) -> super::cmp::Ordering { match *self {} } }
    impl super::hash::Hash for Infallible { fn hash<H: super::hash::Hasher>(&self, _: &mut H) { match *self {} } }
    #[inline] pub const fn identity<T>(x: T) -> T { x }
    macro_rules! widen { ($($a:ty => $($b:ty)*;)*) => { $($( impl From<$a> for $b { #[inline] fn from(x: $a) -> $b { x as $b } } )*)* } }
    widen! { bool => u8 u16 u32 u64 u128 usize i8 i16 i32 i64 i128 isize; u8 => char u16 u32 u64 u128 usize i16 i32 i64 i128 isize f32 f64; u16 => u32 u64 u128 usize i32 i64 i128 f32 f64; u32 => u64 u128 i64 i128 f64; u64 => u128 i128; i8 => i16 i32 i64 i128 isize f32 f64; i16 => i32 i64 i128 isize f32 f64; i32 => i64 i128 f64; i64 => i128; char => u32 u64 u128; f32 => f64; }
    macro_rules! bools { ($($t:ty)*) => { $( impl From<bool> for $t { #[inline] fn from(x: bool) -> $t { x as u8 as $t } } )* } }
    bools! { f32 f64 }
}
// Only who has it: there is no formatting yet, so it can neither be called nor implemented by hand.
pub mod fmt {
    #[lang = "Debug"] pub trait Debug {}
    macro_rules! debug { ($($t:ty)*) => { $( impl Debug for $t {} )* } }
    debug! { () i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize bool char str f32 f64 }
    impl<T: ?Sized + Debug> Debug for &T {} impl<T: ?Sized + Debug> Debug for &mut T {} impl<T: Debug> Debug for [T] {} impl<T: ?Sized> Debug for *const T {} impl<T: ?Sized> Debug for *mut T {}
}
pub mod default {
    #[lang = "Default"] pub trait Default: Sized { fn default() -> Self; }
    macro_rules! zero { ($($t:ty)*) => { $( impl Default for $t { #[inline] fn default() -> $t { 0 } } )* } }
    impl Default for f32 { #[inline] fn default() -> f32 { 0.0 } } impl Default for f64 { #[inline] fn default() -> f64 { 0.0 } }
    zero! { i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize }
    impl Default for bool { #[inline] fn default() -> bool { false } }
    impl Default for char { #[inline] fn default() -> char { '\0' } }
    impl Default for () { #[inline] fn default() {} }
    impl Default for &str { #[inline] fn default() -> Self { "" } }
}
pub mod num {
    #[derive(Debug, Clone, PartialEq, Eq, Copy, Hash)] #[non_exhaustive] pub enum IntErrorKind { Empty, InvalidDigit, PosOverflow, NegOverflow, Zero }
    #[derive(Debug, Copy, Clone, PartialEq, Eq)] pub struct TryFromIntError(IntErrorKind);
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
}
pub mod char {
    #[derive(Debug, Copy, Clone, PartialEq, Eq)] pub struct CharTryFromError(());
    #[derive(Debug, Copy, Clone, PartialEq, Eq)] pub struct TryFromCharError(());
    impl TryFrom<u32> for char { type Error = CharTryFromError; #[inline] fn try_from(i: u32) -> Result<char, CharTryFromError> { if (i ^ 0xD800).wrapping_sub(0x800) >= 0x110000 - 0x800 { Err(CharTryFromError(())) } else { Ok(unsafe { super::mem::transmute(i) }) } } }
    macro_rules! narrow { ($($t:ident)*) => { $( impl TryFrom<char> for $t { type Error = TryFromCharError; #[inline] fn try_from(c: char) -> Result<$t, TryFromCharError> { match $t::try_from(c as u32) { Ok(x) => Ok(x), Err(_) => Err(TryFromCharError(())) } } } )* } }
    narrow! { u8 u16 }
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
    impl Hash for bool { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_u8(*self as u8) } }
    impl Hash for char { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_u32(*self as u32) } }
    impl Hash for str { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_str(self) } }
    impl Hash for ! { #[inline] fn hash<H: Hasher>(&self, _: &mut H) { *self } }
    impl Hash for () { #[inline] fn hash<H: Hasher>(&self, _: &mut H) {} }
    impl<T: ?Sized + Hash> Hash for &T { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { (**self).hash(state) } }
    impl<T: ?Sized + Hash> Hash for &mut T { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { (**self).hash(state) } }
    impl<T: Hash> Hash for [T] { #[inline] fn hash<H: Hasher>(&self, state: &mut H) { state.write_length_prefix(self.len()); Hash::hash_slice(self, state) } }
}
/// What rustc compiles to instructions, under its names. The bodies are for backends that do not know them.
pub mod intrinsics {
    pub trait Bits: Copy { fn ctpop(self) -> u32; fn ctlz(self) -> u32; fn cttz(self) -> u32; fn bswap(self) -> Self; fn bitreverse(self) -> Self;
        fn add_with_overflow(self, y: Self) -> (Self, bool); fn sub_with_overflow(self, y: Self) -> (Self, bool); fn mul_with_overflow(self, y: Self) -> (Self, bool); }
    macro_rules! bits { ($($t:ident $u:ident $n:literal $s:tt)*) => { $( impl Bits for $t {
        fn ctpop(self) -> u32 { let mut x = self as $u; let mut n = 0; while x != 0 { x &= x - 1; n += 1; } n }
        fn ctlz(self) -> u32 { let mut x = self as $u; let mut n = $n; let mut c = $n / 2; while c != 0 { let y = x >> c; if y != 0 { n -= c; x = y; } c >>= 1; } n - x as u32 }
        fn cttz(self) -> u32 { let x = self as $u; if x == 0 { $n } else { ((x & x.wrapping_neg()) - 1).ctpop() } }
        fn bswap(self) -> $t { let mut x = self as $u; let mut r: $u = 0; let mut i = 0; while i < $n { r = r << 4 << 4 | x & 255; x = x >> 4 >> 4; i += 8; } r as $t }
        fn bitreverse(self) -> $t { let mut x = self as $u; let mut r: $u = 0; let mut i = 0; while i < $n { r = r << 1 | x & 1; x >>= 1; i += 1; } r as $t }
        bits! { $s $t }
    } )* };
    (u $t:ident) => {
        #[inline] fn add_with_overflow(self, y: $t) -> ($t, bool) { let r = self.wrapping_add(y); (r, r < self) }
        #[inline] fn sub_with_overflow(self, y: $t) -> ($t, bool) { (self.wrapping_sub(y), self < y) }
        fn mul_with_overflow(self, y: $t) -> ($t, bool) { let r = self.wrapping_mul(y); (r, self != 0 && r / self != y) } };
    (i $t:ident) => {
        #[inline] fn add_with_overflow(self, y: $t) -> ($t, bool) { let r = self.wrapping_add(y); (r, (self ^ r) & (y ^ r) < 0) }
        #[inline] fn sub_with_overflow(self, y: $t) -> ($t, bool) { let r = self.wrapping_sub(y); (r, (self ^ y) & (self ^ r) < 0) }
        fn mul_with_overflow(self, y: $t) -> ($t, bool) { let r = self.wrapping_mul(y); (r, if self == -1 { y == $t::MIN } else { self != 0 && r / self != y }) } } }
    bits! { i8 u8 8 i i16 u16 16 i i32 u32 32 i i64 u64 64 i u8 u8 8 u u16 u16 16 u u32 u32 32 u u64 u64 64 u }
    #[cfg(target_pointer_width = "64")] bits! { isize usize 64 i usize usize 64 u }
    #[cfg(target_pointer_width = "32")] bits! { isize usize 32 i usize usize 32 u }
    #[inline] pub const fn ctpop<T: Bits>(x: T) -> u32 { x.ctpop() }
    #[inline] pub const fn ctlz<T: Bits>(x: T) -> u32 { x.ctlz() }
    #[inline] pub const fn cttz<T: Bits>(x: T) -> u32 { x.cttz() }
    #[inline] pub const fn bswap<T: Bits>(x: T) -> T { x.bswap() }
    #[inline] pub const fn bitreverse<T: Bits>(x: T) -> T { x.bitreverse() }
    #[inline] pub const fn add_with_overflow<T: Bits>(x: T, y: T) -> (T, bool) { x.add_with_overflow(y) }
    #[inline] pub const fn sub_with_overflow<T: Bits>(x: T, y: T) -> (T, bool) { x.sub_with_overflow(y) }
    #[inline] pub const fn mul_with_overflow<T: Bits>(x: T, y: T) -> (T, bool) { x.mul_with_overflow(y) }
    #[rustc_intrinsic] pub const fn size_of<T>() -> usize { size_of::<T>() }
    #[rustc_intrinsic] pub const fn align_of<T>() -> usize { align_of::<T>() }
    #[rustc_intrinsic] pub const fn needs_drop<T>() -> bool { needs_drop::<T>() }
    // The rest is not of rustc's: an error unless both types have the same size; a value that is not there yet.
    #[rustc_intrinsic] pub const fn same_size<A, B>() { same_size::<A, B>() }
    #[rustc_intrinsic] pub const fn uninit<T>() -> T { uninit::<T>() }
    #[rustc_intrinsic] pub unsafe fn drop_in_place<T: ?Sized>(p: *mut T) { drop_in_place(p) }
}
pub mod marker {
    #[lang = "sized"] pub trait Sized {}
    #[lang = "copy"] pub trait Copy: Clone {}
    #[lang = "send"] pub unsafe auto trait Send {}
    impl<T: ?Sized> !Send for *const T {} impl<T: ?Sized> !Send for *mut T {}
    unsafe impl<T: Sync + ?Sized> Send for &T {}
    #[lang = "sync"] pub unsafe auto trait Sync {}
    impl<T: ?Sized> !Sync for *const T {} impl<T: ?Sized> !Sync for *mut T {}
    #[lang = "unpin"] pub auto trait Unpin {}
    #[derive(Debug, Default, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)] pub struct PhantomPinned;
    impl !Unpin for PhantomPinned {}
    impl<T: ?Sized> Unpin for &T {} impl<T: ?Sized> Unpin for &mut T {} impl<T: ?Sized> Unpin for *const T {} impl<T: ?Sized> Unpin for *mut T {}
    #[lang = "phantom_data"] pub struct PhantomData<T: ?Sized>;
    impl<T: ?Sized> Clone for PhantomData<T> { #[inline] fn clone(&self) -> Self { PhantomData } }
    impl<T: ?Sized> Copy for PhantomData<T> {}
    impl<T: ?Sized> PartialEq for PhantomData<T> { #[inline] fn eq(&self, _: &PhantomData<T>) -> bool { true } }
    impl<T: ?Sized> Eq for PhantomData<T> {}
    impl<T: ?Sized> PartialOrd for PhantomData<T> { #[inline] fn partial_cmp(&self, _: &PhantomData<T>) -> Option<super::cmp::Ordering> { Some(super::cmp::Ordering::Equal) } }
    impl<T: ?Sized> Ord for PhantomData<T> { #[inline] fn cmp(&self, _: &PhantomData<T>) -> super::cmp::Ordering { super::cmp::Ordering::Equal } }
    impl<T: ?Sized> super::hash::Hash for PhantomData<T> { #[inline] fn hash<H: super::hash::Hasher>(&self, _: &mut H) {} }
    impl<T: ?Sized> Default for PhantomData<T> { #[inline] fn default() -> Self { PhantomData } }
    impl<T: ?Sized> super::fmt::Debug for PhantomData<T> {}
}
pub mod clone { #[lang = "clone"] pub trait Clone: Sized { fn clone(&self) -> Self; #[inline] fn clone_from(&mut self, source: &Self) { *self = source.clone() } } }
pub mod hint {
    #[inline] pub const fn black_box<T>(dummy: T) -> T { dummy }
    #[inline] pub const unsafe fn unreachable_unchecked() -> ! { panic!("unreachable code was reached") }
    #[inline] pub const unsafe fn assert_unchecked(cond: bool) { if !cond { panic!("unreachable code was reached") } }
    #[inline] pub fn spin_loop() {}
    #[inline] pub const fn must_use<T>(value: T) -> T { value }
}
pub mod mem {
    use super::intrinsics;
    #[rustc_intrinsic] pub const fn size_of<T>() -> usize { size_of::<T>() }
    #[rustc_intrinsic] pub const fn align_of<T>() -> usize { align_of::<T>() }
    #[rustc_intrinsic] pub const fn needs_drop<T>() -> bool { needs_drop::<T>() }
    #[inline] pub fn min_align_of<T>() -> usize { align_of::<T>() }
    // For a type with a size as a fn value; calls look at what the pointer carries.
    #[rustc_intrinsic] pub const fn size_of_val<T: ?Sized>(val: &T) -> usize { size_of::<T>() }
    #[rustc_intrinsic] pub const fn align_of_val<T: ?Sized>(val: &T) -> usize { align_of::<T>() }
    #[inline] pub const fn replace<T>(dest: &mut T, src: T) -> T { unsafe { let p = dest as *mut T; let r = p.read(); p.write(src); r } }
    #[inline] pub const fn swap<T>(a: &mut T, b: &mut T) { unsafe { let (p, q) = (a as *mut T, b as *mut T); let x = p.read(); p.write(q.read()); q.write(x); } }
    /// Its value is not dropped with it.
    #[lang = "manually_drop"] #[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)] pub struct ManuallyDrop<T> { value: T }
    impl<T> ManuallyDrop<T> { #[inline] pub const fn new(value: T) -> ManuallyDrop<T> { ManuallyDrop { value } } #[inline] pub const fn into_inner(slot: ManuallyDrop<T>) -> T { slot.value } }
    impl<T> super::ops::Deref for ManuallyDrop<T> { type Target = T; #[inline] fn deref(&self) -> &T { &self.value } }
    #[inline] pub fn take<T: Default>(dest: &mut T) -> T { replace(dest, T::default()) }
    #[inline] pub fn drop<T>(_x: T) {}
    #[inline] pub const fn forget<T>(t: T) { let _x = MaybeUninit::new(t); }
    #[inline] pub const unsafe fn transmute<Src, Dst>(src: Src) -> Dst { intrinsics::same_size::<Src, Dst>(); transmute_copy(&MaybeUninit::new(src)) }
    #[inline] pub const unsafe fn transmute_copy<Src, Dst>(src: &Src) -> Dst { (src as *const Src as *const Dst).read() }
    #[inline] pub const unsafe fn zeroed<T>() -> T { MaybeUninit::zeroed().assume_init() }
    // A union in the real one: what is in it is never dropped, and need not be there.
    #[lang = "maybe_uninit"] #[repr(transparent)] pub struct MaybeUninit<T> { value: T }
    impl<T: Copy> Copy for MaybeUninit<T> {}
    impl<T: Copy> Clone for MaybeUninit<T> { #[inline] fn clone(&self) -> Self { *self } }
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
}
#[macro_export] macro_rules! __addr_of { ($place:expr) => { &raw const $place } }
#[macro_export] macro_rules! __addr_of_mut { ($place:expr) => { &raw mut $place } }
pub mod ptr {
    use super::{cmp::Ordering, intrinsics};
    #[inline] pub const fn null<T>() -> *const T { 0 as *const T }
    #[inline] pub const fn null_mut<T>() -> *mut T { 0 as *mut T }
    #[inline] pub const fn dangling<T>() -> *const T { super::mem::align_of::<T>() as *const T }
    #[inline] pub const fn dangling_mut<T>() -> *mut T { super::mem::align_of::<T>() as *mut T }
    #[inline] pub const fn without_provenance<T>(addr: usize) -> *const T { addr as *const T }
    #[inline] pub const fn without_provenance_mut<T>(addr: usize) -> *mut T { addr as *mut T }
    #[inline] pub fn with_exposed_provenance<T>(addr: usize) -> *const T { addr as *const T }
    #[inline] pub fn with_exposed_provenance_mut<T>(addr: usize) -> *mut T { addr as *mut T }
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
    #[inline] pub fn addr_eq<T: ?Sized, U: ?Sized>(p: *const T, q: *const U) -> bool { p as *const u8 == q as *const u8 }
    macro_rules! pointer { ($P:ty, $k:ident, [$($a:tt)*] $($m:tt)*) => { impl<T: ?Sized> $P {
        #[inline] pub const fn is_null(self) -> bool { self as *const u8 == 0 as *const u8 }
        #[inline] pub const fn cast<U>(self) -> pointer!(@ $k U) { self as pointer!(@ $k U) }
        #[inline] pub fn addr(self) -> usize { self as *const u8 as usize }
        #[inline] pub fn expose_provenance(self) -> usize { self as *const u8 as usize }
        #[inline] pub const unsafe fn as_ref<'a>(self) -> Option<&'a T> { if self.is_null() { None } else { Some(&*self) } }
        $($a)*
    } impl<T> $P {
        #[inline] pub const unsafe fn offset(self, count: isize) -> $P { self.add(count as usize) }
        #[inline] pub const unsafe fn sub(self, count: usize) -> $P { self.add(count.wrapping_neg()) }
        #[inline] pub const fn wrapping_offset(self, count: isize) -> $P { unsafe { self.add(count as usize) } }
        #[inline] pub const fn wrapping_add(self, count: usize) -> $P { unsafe { self.add(count) } }
        #[inline] pub const fn wrapping_sub(self, count: usize) -> $P { unsafe { self.add(count.wrapping_neg()) } }
        #[inline] pub const unsafe fn byte_add(self, count: usize) -> $P { (self as pointer!(@ $k u8)).add(count) as $P }
        #[inline] pub const unsafe fn byte_sub(self, count: usize) -> $P { (self as pointer!(@ $k u8)).add(count.wrapping_neg()) as $P }
        #[inline] pub const unsafe fn byte_offset(self, count: isize) -> $P { (self as pointer!(@ $k u8)).add(count as usize) as $P }
        #[inline] pub const fn wrapping_byte_add(self, count: usize) -> $P { unsafe { self.byte_add(count) } }
        #[inline] pub const fn wrapping_byte_sub(self, count: usize) -> $P { unsafe { self.byte_sub(count) } }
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
    pointer! { *const T, c, [#[inline] pub const fn cast_mut(self) -> *mut T { self as *mut T }] }
    pointer! { *mut T, m, [
        #[inline] pub const fn cast_const(self) -> *const T { self as *const T }
        #[inline] pub const unsafe fn as_mut<'a>(self) -> Option<&'a mut T> { if self.is_null() { None } else { Some(&mut *self) } }
        #[inline] pub unsafe fn drop_in_place(self) { drop_in_place(self) }]
        #[inline] pub const unsafe fn write_unaligned(self, val: T) { self.write(val) }
        #[inline] pub unsafe fn write_volatile(self, val: T) { self.write(val) }
        #[inline] pub const unsafe fn write_bytes(self, val: u8, count: usize) { write_bytes(self, val, count) }
        #[inline] pub const unsafe fn copy_from(self, src: *const T, count: usize) { copy(src, self, count) }
        #[inline] pub const unsafe fn copy_from_nonoverlapping(self, src: *const T, count: usize) { copy_nonoverlapping(src, self, count) }
        #[inline] pub const unsafe fn replace(self, src: T) -> T { replace(self, src) }
        #[inline] pub const unsafe fn swap(self, with: *mut T) { swap(self, with) }
    }
    macro_rules! raw { ($($P:ty;)*) => { $(
        impl<T: ?Sized> PartialEq for $P { #[inline] fn eq(&self, o: &$P) -> bool { *self == *o } } impl<T: ?Sized> Eq for $P {}
        impl<T> PartialOrd for $P { #[inline] fn partial_cmp(&self, o: &$P) -> Option<Ordering> { Some(self.cmp(o)) } }
        impl<T> Ord for $P { #[inline] fn cmp(&self, o: &$P) -> Ordering { (*self as usize).cmp(&(*o as usize)) } }
        impl<T> super::hash::Hash for $P { #[inline] fn hash<H: super::hash::Hasher>(&self, state: &mut H) { state.write_usize(*self as usize) } }
    )* } }
    raw! { *const T; *mut T; }
    #[repr(transparent)] pub struct NonNull<T: ?Sized> { pointer: *const T }
    impl<T: ?Sized> !Send for NonNull<T> {} impl<T: ?Sized> !Sync for NonNull<T> {}
    impl<T: ?Sized> Copy for NonNull<T> {}
    impl<T: ?Sized> Clone for NonNull<T> { #[inline] fn clone(&self) -> Self { *self } }
    impl<T: ?Sized> PartialEq for NonNull<T> { #[inline] fn eq(&self, o: &Self) -> bool { self.pointer == o.pointer } }
    impl<T: ?Sized> Eq for NonNull<T> {}
    impl<T> PartialOrd for NonNull<T> { #[inline] fn partial_cmp(&self, o: &Self) -> Option<Ordering> { self.pointer.partial_cmp(&o.pointer) } }
    impl<T> Ord for NonNull<T> { #[inline] fn cmp(&self, o: &Self) -> Ordering { self.pointer.cmp(&o.pointer) } }
    impl<T> super::hash::Hash for NonNull<T> { #[inline] fn hash<H: super::hash::Hasher>(&self, state: &mut H) { self.pointer.hash(state) } }
    impl<T: ?Sized> super::fmt::Debug for NonNull<T> {}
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
    }
    impl<T: ?Sized> From<&mut T> for NonNull<T> { #[inline] fn from(r: &mut T) -> Self { NonNull::from_mut(r) } }
    impl<T: ?Sized> From<&T> for NonNull<T> { #[inline] fn from(r: &T) -> Self { NonNull::from_ref(r) } }
}
pub mod panic {
    pub use self::unwind_safe::{AssertUnwindSafe, RefUnwindSafe, UnwindSafe};
    pub mod unwind_safe {
        use crate::{cell::UnsafeCell, ops::{Deref, DerefMut}, ptr::NonNull};
        #[lang = "unwind_safe"] pub auto trait UnwindSafe {}
        #[lang = "ref_unwind_safe"] pub auto trait RefUnwindSafe {}
        pub struct AssertUnwindSafe<T>(pub T);
        impl<T: ?Sized> !UnwindSafe for &mut T {}
        impl<T: RefUnwindSafe + ?Sized> UnwindSafe for &T {} impl<T: RefUnwindSafe + ?Sized> UnwindSafe for *const T {} impl<T: RefUnwindSafe + ?Sized> UnwindSafe for *mut T {} impl<T: RefUnwindSafe> UnwindSafe for NonNull<T> {}
        impl<T> UnwindSafe for AssertUnwindSafe<T> {}
        impl<T> !RefUnwindSafe for UnsafeCell<T> {}
        impl<T> RefUnwindSafe for AssertUnwindSafe<T> {}
        impl<T> Deref for AssertUnwindSafe<T> { type Target = T; fn deref(&self) -> &T { &self.0 } }
        impl<T> DerefMut for AssertUnwindSafe<T> { fn deref_mut(&mut self) -> &mut T { &mut self.0 } }
    }
}
pub mod cell {
    #[lang = "unsafe_cell"] #[repr(transparent)] pub struct UnsafeCell<T> { value: T }
    impl<T> !Sync for UnsafeCell<T> {}
    impl<T> UnsafeCell<T> {
        #[inline] pub const fn new(value: T) -> UnsafeCell<T> { UnsafeCell { value } }
        #[inline] pub const fn into_inner(self) -> T { self.value }
        #[inline] pub const fn get(&self) -> *mut T { self as *const UnsafeCell<T> as *const T as *mut T }
        #[inline] pub const fn get_mut(&mut self) -> &mut T { &mut self.value }
        #[inline] pub const fn raw_get(this: *const Self) -> *mut T { this as *const T as *mut T }
    }
    impl<T: Default> Default for UnsafeCell<T> { fn default() -> Self { UnsafeCell::new(T::default()) } }
    impl<T> From<T> for UnsafeCell<T> { fn from(t: T) -> Self { UnsafeCell::new(t) } }
    #[repr(transparent)] pub struct Cell<T> { value: UnsafeCell<T> }
    impl<T> Cell<T> {
        #[inline] pub const fn new(value: T) -> Cell<T> { Cell { value: UnsafeCell::new(value) } }
        #[inline] pub fn set(&self, val: T) { self.replace(val); }
        #[inline] pub fn swap(&self, other: &Cell<T>) { if self.as_ptr() != other.as_ptr() { unsafe { super::ptr::swap(self.as_ptr(), other.as_ptr()) } } }
        #[inline] pub const fn replace(&self, val: T) -> T { unsafe { super::ptr::replace(self.as_ptr(), val) } }
        #[inline] pub const fn into_inner(self) -> T { self.value.into_inner() }
        #[inline] pub const fn as_ptr(&self) -> *mut T { self.value.get() }
        #[inline] pub const fn get_mut(&mut self) -> &mut T { self.value.get_mut() }
        #[inline] pub const fn from_mut(t: &mut T) -> &Cell<T> { unsafe { &*(t as *mut T as *const Cell<T>) } }
        #[inline] pub fn take(&self) -> T where T: Default { self.replace(T::default()) }
    }
    impl<T: Copy> Cell<T> { #[inline] pub const fn get(&self) -> T { unsafe { *self.as_ptr() } } #[inline] pub fn update<F: FnOnce(T) -> T>(&self, f: F) { self.set(f(self.get())); } }
    impl<T: Copy> Clone for Cell<T> { #[inline] fn clone(&self) -> Self { Cell::new(self.get()) } }
    impl<T: Default> Default for Cell<T> { fn default() -> Self { Cell::new(T::default()) } }
    impl<T: Copy + PartialEq> PartialEq for Cell<T> { fn eq(&self, o: &Self) -> bool { self.get() == o.get() } }
    impl<T: Copy + Eq> Eq for Cell<T> {}
    impl<T: Copy + PartialOrd> PartialOrd for Cell<T> { fn partial_cmp(&self, o: &Self) -> Option<super::cmp::Ordering> { self.get().partial_cmp(&o.get()) } }
    impl<T: Copy + Ord> Ord for Cell<T> { fn cmp(&self, o: &Self) -> super::cmp::Ordering { self.get().cmp(&o.get()) } }
    impl<T: Copy + super::fmt::Debug> super::fmt::Debug for Cell<T> {}
    impl<T> From<T> for Cell<T> { fn from(t: T) -> Self { Cell::new(t) } }
}
pub mod option {
    use self::Option::*;
    impl bool { #[inline] pub fn then<T, F: FnOnce() -> T>(self, f: F) -> Option<T> { if self { Some(f()) } else { None } } #[inline] pub fn then_some<T>(self, t: T) -> Option<T> { if self { Some(t) } else { None } } }
    #[lang = "Option"] #[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)] pub enum Option<T> { None, Some(T) }
    impl<T> Option<T> {
        #[inline] pub fn is_some(&self) -> bool { matches!(*self, Some(_)) }
        #[inline] pub fn is_none(&self) -> bool { !self.is_some() }
        #[inline] pub fn is_some_and<F: FnOnce(T) -> bool>(self, f: F) -> bool { match self { None => false, Some(x) => f(x) } }
        #[inline] pub fn is_none_or<F: FnOnce(T) -> bool>(self, f: F) -> bool { match self { None => true, Some(x) => f(x) } }
        #[inline] pub fn as_ref(&self) -> Option<&T> { match *self { Some(ref x) => Some(x), None => None } }
        #[inline] pub fn as_mut(&mut self) -> Option<&mut T> { match *self { Some(ref mut x) => Some(x), None => None } }
        #[inline] pub fn expect(self, msg: &str) -> T { match self { Some(x) => x, None => panic!("{}", msg) } }
        #[inline] pub fn unwrap(self) -> T { match self { Some(x) => x, None => panic!("called `Option::unwrap()` on a `None` value") } }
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
        #[inline] pub fn take(&mut self) -> Option<T> { super::mem::replace(self, None) }
        #[inline] pub fn replace(&mut self, value: T) -> Option<T> { super::mem::replace(self, Some(value)) }
        #[inline] pub fn insert(&mut self, value: T) -> &mut T { *self = Some(value); match *self { Some(ref mut x) => x, None => panic!() } }
        #[inline] pub fn get_or_insert_with<F: FnOnce() -> T>(&mut self, f: F) -> &mut T { if self.is_none() { *self = Some(f()); } match *self { Some(ref mut x) => x, None => panic!() } }
        #[inline] pub fn iter(&self) -> Item<&T> { Item(self.as_ref()) }
    }
    impl<T: Copy> Option<&T> { #[inline] pub fn copied(self) -> Option<T> { match self { Some(x) => Some(*x), None => None } } }
    impl<T: Clone> Option<&T> { #[inline] pub fn cloned(self) -> Option<T> { match self { Some(x) => Some(x.clone()), None => None } } }
    impl<T> Default for Option<T> { #[inline] fn default() -> Option<T> { None } }
    impl<T> From<T> for Option<T> { #[inline] fn from(x: T) -> Option<T> { Some(x) } }
    #[derive(Clone)] pub struct Item<T>(Option<T>);
    impl<T> Iterator for Item<T> { type Item = T; #[inline] fn next(&mut self) -> Option<T> { self.0.take() } }
    impl<T> IntoIterator for Option<T> { type Item = T; type IntoIter = Item<T>; #[inline] fn into_iter(self) -> Item<T> { Item(self) } }
}
pub mod result {
    use core::fmt::Debug;
    use self::Result::*;
    #[lang = "Result"] #[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)] pub enum Result<T, E> { Ok(T), Err(E) }
    impl<T, E> Result<T, E> {
        #[inline] pub fn is_ok(&self) -> bool { matches!(*self, Ok(_)) }
        #[inline] pub fn is_err(&self) -> bool { !self.is_ok() }
        #[inline] pub fn ok(self) -> Option<T> { match self { Ok(x) => Some(x), Err(_) => None } }
        #[inline] pub fn err(self) -> Option<E> { match self { Ok(_) => None, Err(x) => Some(x) } }
        #[inline] pub fn as_ref(&self) -> Result<&T, &E> { match *self { Ok(ref x) => Ok(x), Err(ref x) => Err(x) } }
        #[inline] pub fn as_mut(&mut self) -> Result<&mut T, &mut E> { match *self { Ok(ref mut x) => Ok(x), Err(ref mut x) => Err(x) } }
        #[inline] pub fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Result<U, E> { match self { Ok(x) => Ok(f(x)), Err(e) => Err(e) } }
        #[inline] pub fn map_or<U, F: FnOnce(T) -> U>(self, default: U, f: F) -> U { match self { Ok(x) => f(x), Err(_) => default } }
        #[inline] pub fn map_err<G, O: FnOnce(E) -> G>(self, f: O) -> Result<T, G> { match self { Ok(x) => Ok(x), Err(e) => Err(f(e)) } }
        #[inline] pub fn and_then<U, F: FnOnce(T) -> Result<U, E>>(self, f: F) -> Result<U, E> { match self { Ok(x) => f(x), Err(e) => Err(e) } }
        #[inline] pub fn or_else<G, F: FnOnce(E) -> Result<T, G>>(self, f: F) -> Result<T, G> { match self { Ok(x) => Ok(x), Err(e) => f(e) } }
        #[inline] pub fn unwrap_or(self, default: T) -> T { match self { Ok(x) => x, Err(_) => default } }
        #[inline] pub fn unwrap_or_else<F: FnOnce(E) -> T>(self, f: F) -> T { match self { Ok(x) => x, Err(e) => f(e) } }
        #[inline] pub fn unwrap_or_default(self) -> T where T: Default { match self { Ok(x) => x, Err(_) => T::default() } }
        #[inline] pub fn unwrap(self) -> T where E: Debug { match self { Ok(x) => x, Err(_) => panic!("called `Result::unwrap()` on an `Err` value") } }
        #[inline] pub fn expect(self, msg: &str) -> T where E: Debug { match self { Ok(x) => x, Err(_) => panic!("{}", msg) } }
        #[inline] pub fn unwrap_err(self) -> E where T: Debug { match self { Ok(_) => panic!("called `Result::unwrap_err()` on an `Ok` value"), Err(e) => e } }
    }
}
pub mod slice {
    impl<T> [T] {
        #[inline] pub const fn is_empty(&self) -> bool { self.len() == 0 }
        #[inline] pub const fn as_ptr(&self) -> *const T { self as *const [T] as *const T }
        #[inline] pub const fn as_mut_ptr(&mut self) -> *mut T { self as *mut [T] as *mut T }
        #[inline] pub fn iter(&self) -> Iter<'_, T> { Iter { p: if self.len() == 0 { 0 as *const T } else { &self[0] as *const T }, n: self.len() } }
        #[inline] pub fn iter_mut(&mut self) -> IterMut<'_, T> { let n = self.len(); IterMut { p: if n == 0 { 0 as *mut T } else { &mut self[0] as *mut T }, n } }
        #[inline] pub fn first(&self) -> Option<&T> { if self.len() == 0 { None } else { Some(&self[0]) } }
        #[inline] pub fn last(&self) -> Option<&T> { let n = self.len(); if n == 0 { None } else { Some(&self[n - 1]) } }
        #[inline] pub fn get(&self, i: usize) -> Option<&T> { if i < self.len() { Some(&self[i]) } else { None } }
        #[inline] pub fn get_mut(&mut self, i: usize) -> Option<&mut T> { if i < self.len() { Some(&mut self[i]) } else { None } }
        pub fn swap(&mut self, a: usize, b: usize) { unsafe { let p = &mut self[a] as *mut T; let q = &mut self[b] as *mut T; let x = p.read(); p.write(q.read()); q.write(x); } }
        pub fn reverse(&mut self) { let n = self.len(); let mut i = 0; while i < n / 2 { self.swap(i, n - 1 - i); i += 1; } }
        pub fn contains(&self, x: &T) -> bool where T: PartialEq { for i in 0..self.len() { if self[i] == *x { return true; } } false }
        pub fn fill(&mut self, v: T) where T: Clone { for i in 0..self.len() { self[i] = v.clone(); } }
    }
    #[inline] pub const unsafe fn from_raw_parts<'a, T>(data: *const T, len: usize) -> &'a [T] { &*super::ptr::slice_from_raw_parts(data, len) }
    #[inline] pub const unsafe fn from_raw_parts_mut<'a, T>(data: *mut T, len: usize) -> &'a mut [T] { &mut *super::ptr::slice_from_raw_parts_mut(data, len) }
    #[inline] pub const fn from_ref<T>(s: &T) -> &[T] { unsafe { from_raw_parts(s, 1) } }
    #[inline] pub const fn from_mut<T>(s: &mut T) -> &mut [T] { unsafe { from_raw_parts_mut(s, 1) } }
    pub struct Iter<'a, T> { p: *const T, n: usize }
    pub struct IterMut<'a, T> { p: *mut T, n: usize }
    impl<'a, T> Clone for Iter<'a, T> { #[inline] fn clone(&self) -> Self { Iter { p: self.p, n: self.n } } }
    impl<'a, T> Iterator for Iter<'a, T> { type Item = &'a T;
        #[inline] fn next(&mut self) -> Option<&'a T> { if self.n == 0 { None } else { unsafe { let p = self.p; self.p = p.add(1); self.n -= 1; Some(&*p) } } }
        #[inline] fn size_hint(&self) -> (usize, Option<usize>) { (self.n, Some(self.n)) } }
    impl<'a, T> DoubleEndedIterator for Iter<'a, T> { #[inline] fn next_back(&mut self) -> Option<&'a T> { if self.n == 0 { None } else { unsafe { self.n -= 1; Some(&*self.p.add(self.n)) } } } }
    impl<'a, T> ExactSizeIterator for Iter<'a, T> { #[inline] fn len(&self) -> usize { self.n } }
    impl<'a, T> Iterator for IterMut<'a, T> { type Item = &'a mut T;
        #[inline] fn next(&mut self) -> Option<&'a mut T> { if self.n == 0 { None } else { unsafe { let p = self.p; self.p = p.add(1); self.n -= 1; Some(&mut *p) } } }
        #[inline] fn size_hint(&self) -> (usize, Option<usize>) { (self.n, Some(self.n)) } }
    impl<'a, T> DoubleEndedIterator for IterMut<'a, T> { #[inline] fn next_back(&mut self) -> Option<&'a mut T> { if self.n == 0 { None } else { unsafe { self.n -= 1; Some(&mut *self.p.add(self.n)) } } } }
    impl<'a, T> IntoIterator for &'a [T] { type Item = &'a T; type IntoIter = Iter<'a, T>; #[inline] fn into_iter(self) -> Iter<'a, T> { self.iter() } }
    impl<'a, T> IntoIterator for &'a mut [T] { type Item = &'a mut T; type IntoIter = IterMut<'a, T>; #[inline] fn into_iter(self) -> IterMut<'a, T> { self.iter_mut() } }
}
pub mod iter {
    #[lang = "iterator"] pub trait Iterator {
        type Item;
        #[lang = "next"] fn next(&mut self) -> Option<Self::Item>;
        #[inline] fn size_hint(&self) -> (usize, Option<usize>) { (0, None) }
        fn count(self) -> usize where Self: Sized { let mut n = 0; let mut it = self; while let Some(_) = it.next() { n += 1; } n }
        fn last(self) -> Option<Self::Item> where Self: Sized { let mut r = None; let mut it = self; while let Some(x) = it.next() { r = Some(x); } r }
        fn nth(&mut self, n: usize) -> Option<Self::Item> { let mut i = 0; while i < n { if self.next().is_none() { return None; } i += 1; } self.next() }
        #[inline] fn map<B, F: FnMut(Self::Item) -> B>(self, f: F) -> Map<Self, F> where Self: Sized { Map { iter: self, f } }
        #[inline] fn filter<P: FnMut(&Self::Item) -> bool>(self, predicate: P) -> Filter<Self, P> where Self: Sized { Filter { iter: self, predicate } }
        #[inline] fn filter_map<B, F: FnMut(Self::Item) -> Option<B>>(self, f: F) -> FilterMap<Self, F> where Self: Sized { FilterMap { iter: self, f } }
        #[inline] fn flat_map<U: IntoIterator, F: FnMut(Self::Item) -> U>(self, f: F) -> FlatMap<Self, U, F> where Self: Sized { FlatMap { iter: self, f, front: None } }
        #[inline] fn enumerate(self) -> Enumerate<Self> where Self: Sized { Enumerate { iter: self, count: 0 } }
        #[inline] fn zip<U: IntoIterator>(self, other: U) -> Zip<Self, U::IntoIter> where Self: Sized { Zip { a: self, b: other.into_iter() } }
        #[inline] fn chain<U: IntoIterator<Item = Self::Item>>(self, other: U) -> Chain<Self, U::IntoIter> where Self: Sized { Chain { a: Some(self), b: other.into_iter() } }
        #[inline] fn rev(self) -> Rev<Self> where Self: Sized + DoubleEndedIterator { Rev { iter: self } }
        #[inline] fn take(self, n: usize) -> Take<Self> where Self: Sized { Take { iter: self, n } }
        #[inline] fn skip(self, n: usize) -> Skip<Self> where Self: Sized { Skip { iter: self, n } }
        #[inline] fn take_while<P: FnMut(&Self::Item) -> bool>(self, predicate: P) -> TakeWhile<Self, P> where Self: Sized { TakeWhile { iter: self, done: false, predicate } }
        #[inline] fn peekable(self) -> Peekable<Self> where Self: Sized { Peekable { iter: self, peeked: None } }
        #[inline] fn copied<'a, T: Copy>(self) -> Copied<Self> where Self: Sized + Iterator<Item = &'a T> { Copied { it: self } }
        #[inline] fn cloned<'a, T: Clone>(self) -> Cloned<Self> where Self: Sized + Iterator<Item = &'a T> { Cloned { it: self } }
        #[inline] fn fold<B, F: FnMut(B, Self::Item) -> B>(self, init: B, f: F) -> B where Self: Sized { let mut f = f; let mut it = self; let mut acc = init; while let Some(x) = it.next() { acc = f(acc, x); } acc }
        #[inline] fn for_each<F: FnMut(Self::Item)>(self, f: F) where Self: Sized { let mut f = f; let mut it = self; while let Some(x) = it.next() { f(x); } }
        #[inline] fn all<F: FnMut(Self::Item) -> bool>(&mut self, f: F) -> bool { let mut f = f; while let Some(x) = self.next() { if !f(x) { return false; } } true }
        #[inline] fn any<F: FnMut(Self::Item) -> bool>(&mut self, f: F) -> bool { let mut f = f; while let Some(x) = self.next() { if f(x) { return true; } } false }
        #[inline] fn find<P: FnMut(&Self::Item) -> bool>(&mut self, p: P) -> Option<Self::Item> { let mut p = p; while let Some(x) = self.next() { if p(&x) { return Some(x); } } None }
        #[inline] fn position<P: FnMut(Self::Item) -> bool>(&mut self, p: P) -> Option<usize> { let mut p = p; let mut i = 0; while let Some(x) = self.next() { if p(x) { return Some(i); } i += 1; } None }
        fn max(self) -> Option<Self::Item> where Self: Sized, Self::Item: Ord { let mut it = self; let mut r = match it.next() { Some(x) => x, None => return None }; while let Some(x) = it.next() { r = r.max(x); } Some(r) }
        fn min(self) -> Option<Self::Item> where Self: Sized, Self::Item: Ord { let mut it = self; let mut r = match it.next() { Some(x) => x, None => return None }; while let Some(x) = it.next() { r = r.min(x); } Some(r) }
        #[inline] fn sum<S: Sum<Self::Item>>(self) -> S where Self: Sized { S::sum(self) }
        #[inline] fn collect<B: FromIterator<Self::Item>>(self) -> B where Self: Sized { B::from_iter(self) }
    }
    #[lang = "into_iterator"] pub trait IntoIterator { type Item; type IntoIter: Iterator<Item = Self::Item>; #[lang = "into_iter"] fn into_iter(self) -> Self::IntoIter; }
    impl<I: Iterator> IntoIterator for I { type Item = I::Item; type IntoIter = I; #[inline] fn into_iter(self) -> I { self } }
    impl<I: Iterator> Iterator for &mut I { type Item = I::Item; #[inline] fn next(&mut self) -> Option<I::Item> { (**self).next() } }
    pub trait DoubleEndedIterator: Iterator { fn next_back(&mut self) -> Option<Self::Item>; }
    pub trait ExactSizeIterator: Iterator { fn len(&self) -> usize; }
    pub trait FromIterator<A> { fn from_iter<T: IntoIterator<Item = A>>(iter: T) -> Self; }
    /// Hands on what is in `Ok` or `Some`; at the first that is not, it stops and keeps that.
    struct Shunt<'a, I, R> { iter: I, residual: &'a mut Option<R> }
    impl<'a, T, E, I: Iterator<Item = Result<T, E>>> Iterator for Shunt<'a, I, Result<T, E>> { type Item = T; #[inline] fn next(&mut self) -> Option<T> { match self.iter.next() { Some(Ok(x)) => Some(x), Some(Err(e)) => { *self.residual = Some(Err(e)); None } None => None } } }
    impl<'a, T, I: Iterator<Item = Option<T>>> Iterator for Shunt<'a, I, Option<T>> { type Item = T; #[inline] fn next(&mut self) -> Option<T> { match self.iter.next() { Some(Some(x)) => Some(x), Some(None) => { *self.residual = Some(None); None } None => None } } }
    impl<A, E, V: FromIterator<A>> FromIterator<Result<A, E>> for Result<V, E> { fn from_iter<I: IntoIterator<Item = Result<A, E>>>(iter: I) -> Result<V, E> { let mut r: Option<Result<A, E>> = None; let v = V::from_iter(Shunt { iter: iter.into_iter(), residual: &mut r }); match r { Some(Err(e)) => Err(e), _ => Ok(v) } } }
    impl<A, V: FromIterator<A>> FromIterator<Option<A>> for Option<V> { fn from_iter<I: IntoIterator<Item = Option<A>>>(iter: I) -> Option<V> { let mut r: Option<Option<A>> = None; let v = V::from_iter(Shunt { iter: iter.into_iter(), residual: &mut r }); match r { Some(_) => None, None => Some(v) } } }
    pub struct FlatMap<I, U: IntoIterator, F> { iter: I, f: F, front: Option<U::IntoIter> }
    impl<I: Clone, U: IntoIterator, F: Clone> Clone for FlatMap<I, U, F> where U::IntoIter: Clone { fn clone(&self) -> Self { FlatMap { iter: self.iter.clone(), f: self.f.clone(), front: self.front.clone() } } }
    impl<I: Iterator, U: IntoIterator, F: FnMut(I::Item) -> U> Iterator for FlatMap<I, U, F> { type Item = U::Item; #[inline] fn next(&mut self) -> Option<U::Item> { loop { if let Some(ref mut a) = self.front { if let Some(x) = a.next() { return Some(x); } } match self.iter.next() { Some(x) => self.front = Some((self.f)(x).into_iter()), None => return None } } } }
    pub trait Extend<A> { fn extend<T: IntoIterator<Item = A>>(&mut self, iter: T); }
    pub trait Sum<A = Self> { fn sum<I: Iterator<Item = A>>(iter: I) -> Self; }
    macro_rules! ints { ($($t:ty)*) => { $(
        impl Sum for $t { #[inline] fn sum<I: Iterator<Item = $t>>(iter: I) -> $t { let mut it = iter; let mut n = 0; while let Some(x) = it.next() { n += x; } n } }
        impl<'a> Sum<&'a $t> for $t { #[inline] fn sum<I: Iterator<Item = &'a $t>>(iter: I) -> $t { let mut it = iter; let mut n = 0; while let Some(x) = it.next() { n += *x; } n } }
        impl Step for $t { #[inline] fn up(self) -> $t { self.wrapping_add(1) } #[inline] fn down(self) -> $t { self.wrapping_sub(1) } }
    )* } }
    macro_rules! floats { ($($t:ty)*) => { $(
        impl Sum for $t { #[inline] fn sum<I: Iterator<Item = $t>>(iter: I) -> $t { let mut it = iter; let mut n = -0.0; while let Some(x) = it.next() { n += x; } n } }
        impl<'a> Sum<&'a $t> for $t { #[inline] fn sum<I: Iterator<Item = &'a $t>>(iter: I) -> $t { let mut it = iter; let mut n = -0.0; while let Some(x) = it.next() { n += *x; } n } }
    )* } }
    floats! { f32 f64 }
    pub trait Step: Copy + PartialOrd { fn up(self) -> Self; fn down(self) -> Self; }
    ints! { i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize }
    impl<A: Step> Iterator for super::ops::Range<A> { type Item = A; #[inline] fn next(&mut self) -> Option<A> { let x = self.start; if x < self.end { self.start = x.up(); Some(x) } else { None } } }
    impl<A: Step> DoubleEndedIterator for super::ops::Range<A> { #[inline] fn next_back(&mut self) -> Option<A> { if self.start < self.end { self.end = self.end.down(); Some(self.end) } else { None } } }
    impl<A: Step> Iterator for super::ops::RangeFrom<A> { type Item = A; #[inline] fn next(&mut self) -> Option<A> { let x = self.start; self.start = x.up(); Some(x) } }
    impl<A: Step> Iterator for super::ops::RangeInclusive<A> { type Item = A; #[inline] fn next(&mut self) -> Option<A> { if self.exhausted { return None; } let x = self.start; if x < self.end { self.start = x.up(); Some(x) } else { self.exhausted = true; if x == self.end { Some(x) } else { None } } } }
    impl<A: Step> DoubleEndedIterator for super::ops::RangeInclusive<A> { #[inline] fn next_back(&mut self) -> Option<A> { if self.exhausted { return None; } let x = self.end; if self.start < x { self.end = x.down(); Some(x) } else { self.exhausted = true; if x == self.start { Some(x) } else { None } } } }
    #[derive(Clone)] pub struct Map<I, F> { iter: I, f: F }
    impl<B, I: Iterator, F: FnMut(I::Item) -> B> Iterator for Map<I, F> { type Item = B; #[inline] fn next(&mut self) -> Option<B> { match self.iter.next() { Some(x) => Some((self.f)(x)), None => None } } }
    impl<B, I: DoubleEndedIterator, F: FnMut(I::Item) -> B> DoubleEndedIterator for Map<I, F> { #[inline] fn next_back(&mut self) -> Option<B> { match self.iter.next_back() { Some(x) => Some((self.f)(x)), None => None } } }
    #[derive(Clone)] pub struct Filter<I, P> { iter: I, predicate: P }
    impl<I: Iterator, P: FnMut(&I::Item) -> bool> Iterator for Filter<I, P> { type Item = I::Item; #[inline] fn next(&mut self) -> Option<I::Item> { while let Some(x) = self.iter.next() { if (self.predicate)(&x) { return Some(x); } } None } }
    #[derive(Clone)] pub struct FilterMap<I, F> { iter: I, f: F }
    impl<B, I: Iterator, F: FnMut(I::Item) -> Option<B>> Iterator for FilterMap<I, F> { type Item = B; #[inline] fn next(&mut self) -> Option<B> { while let Some(x) = self.iter.next() { if let Some(y) = (self.f)(x) { return Some(y); } } None } }
    #[derive(Clone)] pub struct Enumerate<I> { iter: I, count: usize }
    impl<I: Iterator> Iterator for Enumerate<I> { type Item = (usize, I::Item); #[inline] fn next(&mut self) -> Option<(usize, I::Item)> { match self.iter.next() { Some(x) => { let i = self.count; self.count += 1; Some((i, x)) } None => None } } }
    #[derive(Clone)] pub struct Zip<A, B> { a: A, b: B }
    impl<A: Iterator, B: Iterator> Iterator for Zip<A, B> { type Item = (A::Item, B::Item); #[inline] fn next(&mut self) -> Option<(A::Item, B::Item)> { let x = match self.a.next() { Some(x) => x, None => return None }; match self.b.next() { Some(y) => Some((x, y)), None => None } } }
    #[derive(Clone)] pub struct Chain<A, B> { a: Option<A>, b: B }
    impl<A: Iterator, B: Iterator<Item = A::Item>> Iterator for Chain<A, B> { type Item = A::Item; #[inline] fn next(&mut self) -> Option<A::Item> { if let Some(ref mut a) = self.a { if let Some(x) = a.next() { return Some(x); } } self.a = None; self.b.next() } }
    #[derive(Clone)] pub struct Rev<I> { iter: I }
    impl<I: DoubleEndedIterator> Iterator for Rev<I> { type Item = I::Item; #[inline] fn next(&mut self) -> Option<I::Item> { self.iter.next_back() } }
    #[derive(Clone)] pub struct Take<I> { iter: I, n: usize }
    impl<I: Iterator> Iterator for Take<I> { type Item = I::Item; #[inline] fn next(&mut self) -> Option<I::Item> { if self.n != 0 { self.n -= 1; self.iter.next() } else { None } } }
    #[derive(Clone)] pub struct Skip<I> { iter: I, n: usize }
    impl<I: Iterator> Iterator for Skip<I> { type Item = I::Item; #[inline] fn next(&mut self) -> Option<I::Item> { while self.n > 0 { self.n -= 1; if self.iter.next().is_none() { return None; } } self.iter.next() } }
    #[derive(Clone)] pub struct TakeWhile<I, P> { iter: I, done: bool, predicate: P }
    impl<I: Iterator, P: FnMut(&I::Item) -> bool> Iterator for TakeWhile<I, P> { type Item = I::Item; #[inline] fn next(&mut self) -> Option<I::Item> { if self.done { return None; } match self.iter.next() { Some(x) => if (self.predicate)(&x) { Some(x) } else { self.done = true; None }, None => None } } }
    #[derive(Clone)] pub struct Peekable<I: Iterator> { iter: I, peeked: Option<Option<I::Item>> }
    impl<I: Iterator> Peekable<I> { #[inline] pub fn peek(&mut self) -> Option<&I::Item> { if self.peeked.is_none() { self.peeked = Some(self.iter.next()); } match self.peeked { Some(ref x) => x.as_ref(), None => None } } }
    impl<I: Iterator> Iterator for Peekable<I> { type Item = I::Item; #[inline] fn next(&mut self) -> Option<I::Item> { match self.peeked.take() { Some(x) => x, None => self.iter.next() } } }
    #[derive(Clone)] pub struct Copied<I> { it: I }
    impl<'a, I: Iterator<Item = &'a T>, T: Copy> Iterator for Copied<I> { type Item = T; #[inline] fn next(&mut self) -> Option<T> { match self.it.next() { Some(x) => Some(*x), None => None } } }
    #[derive(Clone)] pub struct Cloned<I> { it: I }
    impl<'a, I: Iterator<Item = &'a T>, T: Clone> Iterator for Cloned<I> { type Item = T; #[inline] fn next(&mut self) -> Option<T> { match self.it.next() { Some(x) => Some(x.clone()), None => None } } }
}
pub mod array {
    use super::{cmp::Ordering::{self, *}, fmt::Debug, hash::{Hash, Hasher}, mem::ManuallyDrop, slice::{Iter, IterMut}};
    macro_rules! eq { ($($b:ty, $a:ty;)*) => { $( impl<T: PartialEq<U>, U, const N: usize> PartialEq<$b> for $a { #[inline] fn eq(&self, o: &$b) -> bool { let a: &[T] = &self[..]; let b: &[U] = &o[..]; *a == *b } } )* } }
    eq! { [U; N], [T; N]; [U], [T; N]; [U; N], [T]; &[U], [T; N]; [U; N], &[T]; &mut [U], [T; N]; [U; N], &mut [T]; }
    impl<T: Eq, const N: usize> Eq for [T; N] {}
    impl<T: PartialOrd, const N: usize> PartialOrd for [T; N] { #[inline] fn partial_cmp(&self, o: &[T; N]) -> Option<Ordering> { let a: &[T] = self; let b: &[T] = o; a.partial_cmp(b) } }
    impl<T: Ord, const N: usize> Ord for [T; N] { #[inline] fn cmp(&self, o: &[T; N]) -> Ordering { let a: &[T] = self; a.cmp(o) } }
    impl<T: Debug, const N: usize> Debug for [T; N] {}
    #[derive(Debug, Copy, Clone)] pub struct TryFromSliceError(());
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
    #[rustc_drops_only_contents] impl<T, const N: usize> Drop for IntoIter<T, N> { #[inline] fn drop(&mut self) { while let Some(_) = self.next() {} } }
}
// Modules of the numbers' names, and what the types themselves have.
macro_rules! float { ($t:ident [$($c:ident $v:literal)*] [$($i:ident $it:ty = $iv:expr;)*]) => {
    pub mod $t { pub mod consts { $( pub const $c: $t = $v; )* } $( pub const $i: $it = $t::$i; )* }
    impl $t { $( pub const $i: $it = $iv; )* }
} }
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
    f32 [MANTISSA_DIGITS u32 = 24; DIGITS u32 = 6; EPSILON f32 = 1.19209290e-07; MIN f32 = -3.40282347e+38; MIN_POSITIVE f32 = 1.17549435e-38; MAX f32 = 3.40282347e+38; MIN_EXP i32 = -125; MAX_EXP i32 = 128; MIN_10_EXP i32 = -37; MAX_10_EXP i32 = 38;]
    f64 [MANTISSA_DIGITS u32 = 53; DIGITS u32 = 15; EPSILON f64 = 2.2204460492503131e-16; MIN f64 = -1.7976931348623157e+308; MIN_POSITIVE f64 = 2.2250738585072014e-308; MAX f64 = 1.7976931348623157e+308; MIN_EXP i32 = -1021; MAX_EXP i32 = 1024; MIN_10_EXP i32 = -307; MAX_10_EXP i32 = 308;]
}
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
            impl<$($T: Debug),*> Debug for ($($T,)*) {}
        }
    }
    tuples! { [] A 0 B 1 C 2 D 3 E 4 F 5 G 6 H 7 I 8 J 9 K 10 L 11 }
}
// The one of a crate is that of its edition.
pub mod prelude {
    pub mod v1 {
        pub use crate::cmp::{Eq, Ord, PartialEq, PartialOrd};
        pub use crate::convert::{AsMut, AsRef, From, Into};
        pub use crate::default::Default;
        pub use crate::marker::{Copy, Send, Sized, Sync, Unpin};
        pub use crate::clone::Clone;
        pub use crate::ops::{Drop, Fn, FnMut, FnOnce};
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
