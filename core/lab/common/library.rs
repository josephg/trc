// The small library that cases see: declarations only, each as the real library has it (`run check-library` asks rustc).
// What runs is built into the interpreter; what has no part there can be named by the real bodies, which are not run.
// Lifetimes are not written where they tell nothing to a lab.

// ---- what the language knows
pub trait Copy: Clone {}
pub trait Clone { fn clone(&self) -> Self; }
pub trait Drop { fn drop(&mut self); }
pub trait Default { fn default() -> Self; }
pub trait From<T> { fn from(value: T) -> Self; }
pub trait Into<T> { fn into(self) -> T; }
impl<T, U: From<T>> Into<U> for T { fn into(self) -> U; }
impl<T> From<T> for T { fn from(value: T) -> T; }
pub trait Deref { type Target: ?Sized; fn deref(&self) -> &Self::Target; }
pub trait DerefMut: Deref { fn deref_mut(&mut self) -> &mut <Self as Deref>::Target; }
pub trait Index<Idx: ?Sized> { type Output: ?Sized; fn index(&self, index: Idx) -> &Self::Output; }
pub trait IndexMut<Idx: ?Sized>: Index<Idx> { fn index_mut(&mut self, index: Idx) -> &mut <Self as Index<Idx>>::Output; }
pub trait FnOnce<Args> { type Output; fn call_once(self, args: Args) -> Self::Output; }
pub trait FnMut<Args>: FnOnce<Args> { fn call_mut(&mut self, args: Args) -> <Self as FnOnce<Args>>::Output; }
pub trait Fn<Args>: FnMut<Args> { fn call(&self, args: Args) -> <Self as FnOnce<Args>>::Output; }
pub trait PartialEq<Rhs: ?Sized = Self> { fn eq(&self, other: &Rhs) -> bool; fn ne(&self, other: &Rhs) -> bool; }
pub trait PartialOrd<Rhs: ?Sized = Self>: PartialEq<Rhs> {
    fn lt(&self, other: &Rhs) -> bool;
    fn le(&self, other: &Rhs) -> bool;
    fn gt(&self, other: &Rhs) -> bool;
    fn ge(&self, other: &Rhs) -> bool;
}
pub trait Neg { type Output; fn neg(self) -> Self::Output; }
pub trait Not { type Output; fn not(self) -> Self::Output; }

macro_rules! operators {
    ($($tr:ident $f:ident $assign:ident $g:ident)*) => { $(
        pub trait $tr<Rhs = Self> { type Output; fn $f(self, rhs: Rhs) -> Self::Output; }
        pub trait $assign<Rhs = Self> { fn $g(&mut self, rhs: Rhs); }
    )* };
}
operators! {
    Add add AddAssign add_assign Sub sub SubAssign sub_assign Mul mul MulAssign mul_assign
    Div div DivAssign div_assign Rem rem RemAssign rem_assign
    BitAnd bitand BitAndAssign bitand_assign BitOr bitor BitOrAssign bitor_assign BitXor bitxor BitXorAssign bitxor_assign
    Shl shl ShlAssign shl_assign Shr shr ShrAssign shr_assign
}

macro_rules! with_self {
    ($t:ident: $($tr:ident $f:ident $assign:ident $g:ident)*) => { $(
        impl $tr for $t { type Output = $t; fn $f(self, rhs: $t) -> $t; }
        impl $tr<&$t> for $t { type Output = $t; fn $f(self, rhs: &$t) -> $t; }
        impl $tr<$t> for &$t { type Output = $t; fn $f(self, rhs: $t) -> $t; }
        impl $tr<&$t> for &$t { type Output = $t; fn $f(self, rhs: &$t) -> $t; }
        impl $assign for $t { fn $g(&mut self, rhs: $t); }
        impl $assign<&$t> for $t { fn $g(&mut self, rhs: &$t); }
    )* };
}
macro_rules! shifts {
    ($t:ident by $($u:ident)*) => { $(
        impl Shl<$u> for $t { type Output = $t; fn shl(self, rhs: $u) -> $t; }
        impl Shr<$u> for $t { type Output = $t; fn shr(self, rhs: $u) -> $t; }
        impl ShlAssign<$u> for $t { fn shl_assign(&mut self, rhs: $u); }
        impl ShrAssign<$u> for $t { fn shr_assign(&mut self, rhs: $u); }
    )* };
}
macro_rules! plain {
    ($($t:ident)*) => { $(
        impl Clone for $t { fn clone(&self) -> $t; }
        impl Copy for $t {}
        impl Default for $t { fn default() -> $t; }
        impl PartialEq for $t { fn eq(&self, other: &$t) -> bool; fn ne(&self, other: &$t) -> bool; }
        impl PartialOrd for $t {
            fn lt(&self, other: &$t) -> bool;
            fn le(&self, other: &$t) -> bool;
            fn gt(&self, other: &$t) -> bool;
            fn ge(&self, other: &$t) -> bool;
        }
        impl Show for $t { fn show(&self); }
    )* };
}
plain! { bool char i8 i16 i32 i64 isize u8 u16 u32 u64 usize }
macro_rules! integers {
    ($($t:ident)*) => { $(
        with_self! { $t:
            Add add AddAssign add_assign Sub sub SubAssign sub_assign Mul mul MulAssign mul_assign
            Div div DivAssign div_assign Rem rem RemAssign rem_assign
            BitAnd bitand BitAndAssign bitand_assign BitOr bitor BitOrAssign bitor_assign BitXor bitxor BitXorAssign bitxor_assign
        }
        shifts! { $t by i8 i16 i32 i64 isize u8 u16 u32 u64 usize }
        impl Not for $t { type Output = $t; fn not(self) -> $t; }
        impl $t {
            pub fn pow(self, exp: u32) -> $t;
            pub fn wrapping_add(self, rhs: $t) -> $t;
            pub fn wrapping_sub(self, rhs: $t) -> $t;
            pub fn wrapping_mul(self, rhs: $t) -> $t;
            pub fn saturating_sub(self, rhs: $t) -> $t;
            pub fn saturating_add(self, rhs: $t) -> $t;
            pub fn checked_add(self, rhs: $t) -> Option<$t>;
            pub fn checked_sub(self, rhs: $t) -> Option<$t>;
            pub fn checked_mul(self, rhs: $t) -> Option<$t>;
            pub fn min_value() -> $t;
            pub fn max_value() -> $t;
            pub fn count_ones(self) -> u32;
            pub fn leading_zeros(self) -> u32;
            pub fn trailing_zeros(self) -> u32;
        }
        impl Ord for $t { fn min(self, other: $t) -> $t; fn max(self, other: $t) -> $t; }
    )* };
}
pub trait Ord: PartialOrd { fn min(self, other: Self) -> Self; fn max(self, other: Self) -> Self; }
integers! { i8 i16 i32 i64 isize u8 u16 u32 u64 usize }
macro_rules! signed { ($($t:ident)*) => { $(
    impl Neg for $t { type Output = $t; fn neg(self) -> $t; }
    impl Neg for &$t { type Output = $t; fn neg(self) -> $t; }
    impl $t { pub fn abs(self) -> $t; }
)* }; }
signed! { i8 i16 i32 i64 isize }
macro_rules! widen { ($($from:ident $to:ident)*) => { $( impl From<$from> for $to { fn from(value: $from) -> $to; } )* }; }
widen! { u8 u16 u8 u32 u8 u64 u8 usize u8 i16 u8 i32 u8 i64 u8 char u16 u32 u16 u64 u16 usize u16 i32 u16 i64 u32 u64 u32 i64
    i8 i16 i8 i32 i8 i64 i16 i32 i16 i64 i32 i64 bool u8 bool i32 bool u32 bool usize char u32 }
impl Not for bool { type Output = bool; fn not(self) -> bool; }
impl BitAnd for bool { type Output = bool; fn bitand(self, rhs: bool) -> bool; }
impl BitOr for bool { type Output = bool; fn bitor(self, rhs: bool) -> bool; }
impl BitXor for bool { type Output = bool; fn bitxor(self, rhs: bool) -> bool; }
impl BitAndAssign for bool { fn bitand_assign(&mut self, rhs: bool); }
impl BitOrAssign for bool { fn bitor_assign(&mut self, rhs: bool); }
impl BitXorAssign for bool { fn bitxor_assign(&mut self, rhs: bool); }

impl<A: PartialEq<B> + ?Sized, B: ?Sized> PartialEq<&B> for &A { fn eq(&self, other: &&B) -> bool; fn ne(&self, other: &&B) -> bool; }
impl<A: PartialOrd<B> + ?Sized, B: ?Sized> PartialOrd<&B> for &A {
    fn lt(&self, other: &&B) -> bool;
    fn le(&self, other: &&B) -> bool;
    fn gt(&self, other: &&B) -> bool;
    fn ge(&self, other: &&B) -> bool;
}
impl PartialEq for () { fn eq(&self, other: &()) -> bool; fn ne(&self, other: &()) -> bool; }
impl Default for () { fn default(); }
impl PartialEq for str { fn eq(&self, other: &str) -> bool; fn ne(&self, other: &str) -> bool; }
impl Default for &str { fn default() -> &str; }

// ---- what a case prints with; the same functions are given to rustc
pub trait Show { fn show(&self); }
impl Show for str { fn show(&self); }
impl Show for String { fn show(&self); }
impl Show for () { fn show(&self); }
impl<T: Show + ?Sized> Show for &T { fn show(&self); }
impl<T: Show + ?Sized> Show for &mut T { fn show(&self); }
impl<T: Show + ?Sized> Show for Box<T> { fn show(&self); }
impl<T: Show> Show for Vec<T> { fn show(&self); }
impl<T: Show> Show for [T] { fn show(&self); }
impl<T: Show> Show for Option<T> { fn show(&self); }
pub fn newline();
// Does nothing, or panics when it is called for the n-th time: the harness runs a program once for each of some n.
pub fn tick();
pub fn fail(text: &str) -> !;
macro_rules! show { ($($e:expr),* $(,)?) => { { $( Show::show(&$e); )* newline() } }; }
// TRIAL: the arguments are evaluated and lent as rustc does it; what the text says is for who writes the code.
macro_rules! println { () => { newline() }; ($f:expr $(, $a:expr)* $(,)?) => { print_these($f, ($(&$a,)*)) }; }
macro_rules! print { ($f:expr $(, $a:expr)* $(,)?) => { print_same_line($f, ($(&$a,)*)) }; }
pub fn print_same_line<T>(text: &str, args: T);
macro_rules! format { ($f:expr $(, $a:expr)* $(,)?) => { format_these($f, ($(&$a,)*)) }; }
pub fn print_these<T>(text: &str, args: T);
pub fn format_these<T>(text: &str, args: T) -> String;
macro_rules! panic { () => { fail("") }; ($text:expr) => { fail($text) }; }
macro_rules! vec {
    () => { Vec::new() };
    ($e:expr; $n:expr) => { from_elem($e, $n) };
    ($($e:expr),+ $(,)?) => { <[_]>::into_vec(Box::new([$($e),+])) };
}
macro_rules! assert { ($e:expr $(, $text:expr)* $(,)?) => { if !$e { $( let _ = &$text; )* fail("assertion failed") } }; }
macro_rules! debug_assert { ($e:expr $(, $text:expr)* $(,)?) => { if !$e { $( let _ = &$text; )* fail("assertion failed") } }; }
macro_rules! assert_eq { ($a:expr, $b:expr $(, $text:expr)* $(,)?) => { match (&$a, &$b) { (left, right) => if !(*left == *right) { $( let _ = &$text; )* fail("not equal") } } }; }
macro_rules! assert_ne { ($a:expr, $b:expr $(, $text:expr)* $(,)?) => { match (&$a, &$b) { (left, right) => if *left == *right { $( let _ = &$text; )* fail("equal") } } }; }
macro_rules! debug_assert_eq { ($a:expr, $b:expr $(, $text:expr)* $(,)?) => { match (&$a, &$b) { (left, right) => if !(*left == *right) { $( let _ = &$text; )* fail("not equal") } } }; }
macro_rules! unreachable { () => { fail("unreachable") }; ($text:expr) => { fail($text) }; }
macro_rules! todo { () => { fail("todo") }; ($text:expr) => { fail($text) }; }
macro_rules! matches { ($e:expr, $p:pat $(if $g:expr)? $(,)?) => { match $e { $p $(if $g)? => true, _ => false } }; }
pub fn from_elem<T: Clone>(elem: T, n: usize) -> Vec<T>;
pub fn drop<T>(x: T);
pub struct Cell<T> { no: T }
impl<T> Cell<T> { pub fn new(value: T) -> Cell<T>; pub fn set(&self, val: T); }
impl<T: Copy> Cell<T> { pub fn get(&self) -> T; }

// ---- Box, Vec, slices, String, str
pub struct Box<T: ?Sized>(T);
impl<T> Box<T> { pub fn new(x: T) -> Box<T>; }
impl<T: ?Sized> Deref for Box<T> { type Target = T; fn deref(&self) -> &T; }
impl<T: ?Sized> DerefMut for Box<T> { fn deref_mut(&mut self) -> &mut T; }
impl<T: Clone> Clone for Box<T> { fn clone(&self) -> Box<T>; }
impl<T: Default> Default for Box<T> { fn default() -> Box<T>; }
impl<T: PartialEq + ?Sized> PartialEq for Box<T> { fn eq(&self, other: &Box<T>) -> bool; fn ne(&self, other: &Box<T>) -> bool; }

pub struct Vec<T> { no: T }
impl<T> Vec<T> {
    pub fn new() -> Vec<T>;
    pub fn with_capacity(capacity: usize) -> Vec<T>;
    pub fn push(&mut self, value: T);
    pub fn pop(&mut self) -> Option<T>;
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    pub fn clear(&mut self);
    pub fn truncate(&mut self, len: usize);
    pub fn insert(&mut self, index: usize, element: T);
    pub fn remove(&mut self, index: usize) -> T;
    pub fn capacity(&self) -> usize;
    pub fn as_slice(&self) -> &[T];
    pub fn as_mut_slice(&mut self) -> &mut [T];
}
impl<T: Clone> Vec<T> { pub fn extend_from_slice(&mut self, other: &[T]); }
impl<T> Deref for Vec<T> { type Target = [T]; fn deref(&self) -> &[T]; }
impl<T> DerefMut for Vec<T> { fn deref_mut(&mut self) -> &mut [T]; }
impl<T: Clone> Clone for Vec<T> { fn clone(&self) -> Vec<T>; }
impl<T> Default for Vec<T> { fn default() -> Vec<T>; }
impl<T: PartialEq<U>, U> PartialEq<Vec<U>> for Vec<T> { fn eq(&self, other: &Vec<U>) -> bool; fn ne(&self, other: &Vec<U>) -> bool; }
impl<T: PartialEq<U>, U> PartialEq<[U]> for [T] { fn eq(&self, other: &[U]) -> bool; fn ne(&self, other: &[U]) -> bool; }
impl<T, I: SliceIndex<[T]>> Index<I> for Vec<T> { type Output = <I as SliceIndex<[T]>>::Output; fn index(&self, index: I) -> &<I as SliceIndex<[T]>>::Output; }
impl<T, I: SliceIndex<[T]>> IndexMut<I> for Vec<T> { fn index_mut(&mut self, index: I) -> &mut <I as SliceIndex<[T]>>::Output; }
impl<T, I: SliceIndex<[T]>> Index<I> for [T] { type Output = <I as SliceIndex<[T]>>::Output; fn index(&self, index: I) -> &<I as SliceIndex<[T]>>::Output; }
impl<T, I: SliceIndex<[T]>> IndexMut<I> for [T] { fn index_mut(&mut self, index: I) -> &mut <I as SliceIndex<[T]>>::Output; }
pub trait SliceIndex<T: ?Sized> { type Output: ?Sized; }
impl<T> SliceIndex<[T]> for usize { type Output = T; }
macro_rules! ranges { ($($r:ident<$i:ident>)*) => { $(
    impl<T> SliceIndex<[T]> for $r<$i> { type Output = [T]; }
    impl SliceIndex<str> for $r<$i> { type Output = str; }
)* }; }
ranges! { Range<usize> RangeInclusive<usize> RangeFrom<usize> RangeTo<usize> }
impl<T> SliceIndex<[T]> for RangeFull { type Output = [T]; }
impl SliceIndex<str> for RangeFull { type Output = str; }
impl<I: SliceIndex<str>> Index<I> for str { type Output = <I as SliceIndex<str>>::Output; fn index(&self, index: I) -> &<I as SliceIndex<str>>::Output; }
impl<I: SliceIndex<str>> Index<I> for String { type Output = <I as SliceIndex<str>>::Output; fn index(&self, index: I) -> &<I as SliceIndex<str>>::Output; }
impl<T> [T] {
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    pub fn first(&self) -> Option<&T>;
    pub fn last(&self) -> Option<&T>;
    pub fn iter(&self) -> Iter<T>;
    pub fn into_vec(self: Box<[T]>) -> Vec<T>;
    pub fn swap(&mut self, a: usize, b: usize);
    pub fn reverse(&mut self);
}
impl<T: Clone> [T] { pub fn to_vec(&self) -> Vec<T>; }

pub struct String { no: () }
impl String {
    pub fn new() -> String;
    pub fn with_capacity(capacity: usize) -> String;
    pub fn push(&mut self, ch: char);
    pub fn push_str(&mut self, string: &str);
    pub fn as_str(&self) -> &str;
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    pub fn clear(&mut self);
}
impl From<&str> for String { fn from(value: &str) -> String; }
impl From<char> for String { fn from(value: char) -> String; }
impl Deref for String { type Target = str; fn deref(&self) -> &str; }
impl DerefMut for String { fn deref_mut(&mut self) -> &mut str; }
impl Clone for String { fn clone(&self) -> String; }
impl Default for String { fn default() -> String; }
impl PartialEq for String { fn eq(&self, other: &String) -> bool; fn ne(&self, other: &String) -> bool; }
impl PartialEq<str> for String { fn eq(&self, other: &str) -> bool; fn ne(&self, other: &str) -> bool; }
impl PartialEq<&str> for String { fn eq(&self, other: &&str) -> bool; fn ne(&self, other: &&str) -> bool; }
impl PartialEq<String> for str { fn eq(&self, other: &String) -> bool; fn ne(&self, other: &String) -> bool; }
impl PartialEq<String> for &str { fn eq(&self, other: &String) -> bool; fn ne(&self, other: &String) -> bool; }
impl Add<&str> for String { type Output = String; fn add(self, rhs: &str) -> String; }
impl AddAssign<&str> for String { fn add_assign(&mut self, rhs: &str); }
impl str {
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    pub fn as_bytes(&self) -> &[u8];
}
pub trait ToString { fn to_string(&self) -> String; }
impl ToString for str { fn to_string(&self) -> String; }
pub trait ToOwned { type Owned; fn to_owned(&self) -> Self::Owned; }
impl ToOwned for str { type Owned = String; fn to_owned(&self) -> String; }
impl<T: Clone> ToOwned for T { type Owned = T; fn to_owned(&self) -> T; }
impl<T: Clone> ToOwned for [T] { type Owned = Vec<T>; fn to_owned(&self) -> Vec<T>; }

// ---- Option, Result
#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub enum Option<T> { None, Some(T) }
impl<T> Default for Option<T> { fn default() -> Option<T>; }
impl<T> From<T> for Option<T> { fn from(value: T) -> Option<T>; }
impl<T> Option<T> {
    pub fn is_some(&self) -> bool;
    pub fn is_none(&self) -> bool;
    pub fn unwrap(self) -> T;
    pub fn expect(self, msg: &str) -> T;
    pub fn unwrap_or(self, default: T) -> T;
    pub fn unwrap_or_else<F: FnOnce() -> T>(self, f: F) -> T;
    pub fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Option<U>;
    pub fn map_or<U, F: FnOnce(T) -> U>(self, default: U, f: F) -> U;
    pub fn and_then<U, F: FnOnce(T) -> Option<U>>(self, f: F) -> Option<U>;
    pub fn ok_or<E>(self, err: E) -> Result<T, E>;
    pub fn ok_or_else<E, F: FnOnce() -> E>(self, err: F) -> Result<T, E>;
    pub fn or(self, optb: Option<T>) -> Option<T>;
    pub fn as_ref(&self) -> Option<&T>;
    pub fn as_mut(&mut self) -> Option<&mut T>;
    pub fn take(&mut self) -> Option<T>;
    pub fn replace(&mut self, value: T) -> Option<T>;
}
impl<T: Default> Option<T> { pub fn unwrap_or_default(self) -> T; }
impl<T: Clone> Option<&T> { pub fn cloned(self) -> Option<T>; }
impl<T: Copy> Option<&T> { pub fn copied(self) -> Option<T>; }
#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub enum Result<T, E> { Ok(T), Err(E) }
impl<T, E> Result<T, E> {
    pub fn is_ok(&self) -> bool;
    pub fn is_err(&self) -> bool;
    pub fn ok(self) -> Option<T>;
    pub fn err(self) -> Option<E>;
    pub fn map<U, F: FnOnce(T) -> U>(self, op: F) -> Result<U, E>;
    pub fn map_err<F, O: FnOnce(E) -> F>(self, op: O) -> Result<T, F>;
    pub fn and_then<U, F: FnOnce(T) -> Result<U, E>>(self, op: F) -> Result<U, E>;
    pub fn unwrap_or(self, default: T) -> T;
    pub fn as_ref(&self) -> Result<&T, &E>;
}

// `?`, with the names that it has in rustc. A lab may as well write the branch and the call of `From::from` itself.
pub enum Infallible {}
pub enum ControlFlow<B, C> { Continue(C), Break(B) }
pub trait Try: FromResidual<<Self as Try>::Residual> { type Output; type Residual; fn from_output(output: Self::Output) -> Self; fn branch(self) -> ControlFlow<Self::Residual, Self::Output>; }
pub trait FromResidual<R> { fn from_residual(residual: R) -> Self; }
impl<T> Try for Option<T> { type Output = T; type Residual = Option<Infallible>; fn from_output(output: T) -> Option<T>; fn branch(self) -> ControlFlow<Option<Infallible>, T>; }
impl<T, E> Try for Result<T, E> { type Output = T; type Residual = Result<Infallible, E>; fn from_output(output: T) -> Result<T, E>; fn branch(self) -> ControlFlow<Result<Infallible, E>, T>; }
impl<T> FromResidual<Option<Infallible>> for Option<T> { fn from_residual(residual: Option<Infallible>) -> Option<T>; }
impl<T, E, F: From<E>> FromResidual<Result<Infallible, E>> for Result<T, F> { fn from_residual(residual: Result<Infallible, E>) -> Result<T, F>; }

// ---- iterators and ranges
pub trait Iterator {
    type Item;
    fn next(&mut self) -> Option<Self::Item>;
    fn map<B, F: FnMut(Self::Item) -> B>(self, f: F) -> Map<Self, F>;
    fn filter<P: FnMut(&Self::Item) -> bool>(self, predicate: P) -> Filter<Self, P>;
    fn rev(self) -> Rev<Self> where Self: DoubleEndedIterator;
    fn enumerate(self) -> Enumerate<Self>;
    fn collect<B: FromIterator<Self::Item>>(self) -> B;
    fn fold<B, F: FnMut(B, Self::Item) -> B>(self, init: B, f: F) -> B;
    fn for_each<F: FnMut(Self::Item)>(self, f: F);
    fn all<F: FnMut(Self::Item) -> bool>(&mut self, f: F) -> bool;
    fn any<F: FnMut(Self::Item) -> bool>(&mut self, f: F) -> bool;
    fn count(self) -> usize;
}
pub trait DoubleEndedIterator: Iterator { fn next_back(&mut self) -> Option<<Self as Iterator>::Item>; }
pub trait IntoIterator { type Item; type IntoIter: Iterator<Item = Self::Item>; fn into_iter(self) -> Self::IntoIter; }
pub trait FromIterator<A> { fn from_iter<T: IntoIterator<Item = A>>(iter: T) -> Self; }
impl<I: Iterator> IntoIterator for I { type Item = <I as Iterator>::Item; type IntoIter = I; fn into_iter(self) -> I; }
impl<T> FromIterator<T> for Vec<T> { fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Vec<T>; }
impl FromIterator<char> for String { fn from_iter<I: IntoIterator<Item = char>>(iter: I) -> String; }
impl<A, V: FromIterator<A>> FromIterator<Option<A>> for Option<V> { fn from_iter<I: IntoIterator<Item = Option<A>>>(iter: I) -> Option<V>; }

pub struct Iter<T> { no: T }
impl<T> Iterator for Iter<T> { type Item = &T; fn next(&mut self) -> Option<&T>; }
impl<T> DoubleEndedIterator for Iter<T> { fn next_back(&mut self) -> Option<&T>; }
pub struct IterMut<T> { no: T }
impl<T> Iterator for IterMut<T> { type Item = &mut T; fn next(&mut self) -> Option<&mut T>; }
pub struct IntoIter<T> { no: T }
impl<T> Iterator for IntoIter<T> { type Item = T; fn next(&mut self) -> Option<T>; }
impl<T> IntoIterator for Vec<T> { type Item = T; type IntoIter = IntoIter<T>; fn into_iter(self) -> IntoIter<T>; }
impl<T> IntoIterator for &Vec<T> { type Item = &T; type IntoIter = Iter<T>; fn into_iter(self) -> Iter<T>; }
impl<T> IntoIterator for &mut Vec<T> { type Item = &mut T; type IntoIter = IterMut<T>; fn into_iter(self) -> IterMut<T>; }
impl<T> IntoIterator for &[T] { type Item = &T; type IntoIter = Iter<T>; fn into_iter(self) -> Iter<T>; }
pub struct Map<I, F> { iter: I, f: F }
impl<B, I: Iterator, F: FnMut(<I as Iterator>::Item) -> B> Iterator for Map<I, F> { type Item = B; fn next(&mut self) -> Option<B>; }
pub struct Filter<I, P> { iter: I, predicate: P }
impl<I: Iterator, P: FnMut(&<I as Iterator>::Item) -> bool> Iterator for Filter<I, P> { type Item = <I as Iterator>::Item; fn next(&mut self) -> Option<<I as Iterator>::Item>; }
pub struct Rev<T> { iter: T }
impl<I: DoubleEndedIterator> Iterator for Rev<I> { type Item = <I as Iterator>::Item; fn next(&mut self) -> Option<<I as Iterator>::Item>; }
pub struct Enumerate<I> { iter: I, count: usize }
impl<I: Iterator> Iterator for Enumerate<I> { type Item = (usize, <I as Iterator>::Item); fn next(&mut self) -> Option<(usize, <I as Iterator>::Item)>; }

#[derive(Clone, Default, PartialEq)]
pub struct Range<Idx> { pub start: Idx, pub end: Idx }
#[derive(Clone, PartialEq)]
pub struct RangeInclusive<Idx> { start: Idx, end: Idx, exhausted: bool }
impl<Idx> RangeInclusive<Idx> { pub fn new(start: Idx, end: Idx) -> RangeInclusive<Idx>; }
#[derive(Clone, PartialEq)]
pub struct RangeFrom<Idx> { pub start: Idx }
#[derive(Clone, Copy, PartialEq)]
pub struct RangeTo<Idx> { pub end: Idx }
#[derive(Clone, Copy, Default, PartialEq)]
pub struct RangeFull;
pub trait Step: Clone + PartialOrd {}
macro_rules! steps { ($($t:ident)*) => { $( impl Step for $t {} )* }; }
steps! { i8 i16 i32 i64 isize u8 u16 u32 u64 usize char }
impl<A: Step> Iterator for Range<A> { type Item = A; fn next(&mut self) -> Option<A>; }
impl<A: Step> DoubleEndedIterator for Range<A> { fn next_back(&mut self) -> Option<A>; }
impl<A: Step> Iterator for RangeInclusive<A> { type Item = A; fn next(&mut self) -> Option<A>; }
