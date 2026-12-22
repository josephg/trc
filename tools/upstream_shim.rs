// NOT the standard library: a stand-in for tests of other compilers, until derust has a library of its own (tools/upstream.py --shim). Written in
// what derust can do today. Printing evaluates its arguments and prints nothing. Nothing here may be used to claim that a test passes: its status is `shim`.
#[macro_export] macro_rules! println { () => { () }; ($f:literal $(,)?) => { () }; ($f:literal, $($r:tt)*) => { crate::shim_args!($($r)*) } }
#[macro_export] macro_rules! print { ($($r:tt)*) => { crate::println!($($r)*) } }
#[macro_export] macro_rules! eprintln { ($($r:tt)*) => { crate::println!($($r)*) } }
#[macro_export] macro_rules! eprint { ($($r:tt)*) => { crate::println!($($r)*) } }
#[macro_export] macro_rules! shim_args { ($n:ident = $e:expr $(, $($r:tt)*)?) => { { let _ = &$e; crate::shim_args!($($($r)*)?); } }; ($e:expr $(, $($r:tt)*)?) => { { let _ = &$e; crate::shim_args!($($($r)*)?); } }; () => { () } }
#[allow(dead_code)]
pub mod std {
    pub mod prelude {
        pub use crate::std::option::Option::{self, None, Some}; pub use crate::std::result::Result::{self, Err, Ok}; pub use crate::std::mem::drop;
        pub use crate::std::marker::{Send, Sync, Unpin}; pub use crate::std::default::Default; pub use crate::std::convert::{From, Into};
    }
    pub mod option {
        #[derive(Clone, Copy)] pub enum Option<T> { None, Some(T) }
        impl<T> Option<T> {
            pub fn is_some(&self) -> bool { match self { Option::Some(_) => true, Option::None => false } }
            pub fn is_none(&self) -> bool { !self.is_some() }
            pub fn unwrap(self) -> T { match self { Option::Some(x) => x, Option::None => panic!() } }
            pub fn expect(self, _m: &str) -> T { self.unwrap() }
            pub fn unwrap_or(self, d: T) -> T { match self { Option::Some(x) => x, Option::None => d } }
            pub fn unwrap_or_else<F: FnOnce() -> T>(self, f: F) -> T { match self { Option::Some(x) => x, Option::None => f() } }
            pub fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Option<U> { match self { Option::Some(x) => Option::Some(f(x)), Option::None => Option::None } }
            pub fn and_then<U, F: FnOnce(T) -> Option<U>>(self, f: F) -> Option<U> { match self { Option::Some(x) => f(x), Option::None => Option::None } }
            pub fn as_ref(&self) -> Option<&T> { match self { Option::Some(x) => Option::Some(x), Option::None => Option::None } }
            pub fn as_mut(&mut self) -> Option<&mut T> { match self { Option::Some(x) => Option::Some(x), Option::None => Option::None } }
            pub fn take(&mut self) -> Option<T> { crate::std::mem::replace(self, Option::None) }
        }
    }
    pub mod result {
        use crate::std::option::Option;
        #[derive(Clone, Copy)] pub enum Result<T, E> { Ok(T), Err(E) }
        impl<T, E> Result<T, E> {
            pub fn is_ok(&self) -> bool { match self { Result::Ok(_) => true, Result::Err(_) => false } }
            pub fn is_err(&self) -> bool { !self.is_ok() }
            pub fn unwrap(self) -> T { match self { Result::Ok(x) => x, Result::Err(_) => panic!() } }
            pub fn expect(self, _m: &str) -> T { self.unwrap() }
            pub fn unwrap_err(self) -> E { match self { Result::Ok(_) => panic!(), Result::Err(e) => e } }
            pub fn ok(self) -> Option<T> { match self { Result::Ok(x) => Option::Some(x), Result::Err(_) => Option::None } }
            pub fn err(self) -> Option<E> { match self { Result::Ok(_) => Option::None, Result::Err(e) => Option::Some(e) } }
            pub fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Result<U, E> { match self { Result::Ok(x) => Result::Ok(f(x)), Result::Err(e) => Result::Err(e) } }
            pub fn map_err<U, F: FnOnce(E) -> U>(self, f: F) -> Result<T, U> { match self { Result::Ok(x) => Result::Ok(x), Result::Err(e) => Result::Err(f(e)) } }
        }
    }
    pub mod mem {
        pub fn size_of<T>() -> usize { core::mem::size_of::<T>() }
        pub fn size_of_val<T>(_: &T) -> usize { core::mem::size_of::<T>() }
        pub fn drop<T>(_: T) {}
        pub fn replace<T>(a: &mut T, b: T) -> T { unsafe { let p = a as *mut T; let r = p.read(); p.write(b); r } }
        pub fn swap<T>(a: &mut T, b: &mut T) { unsafe { let (p, q) = (a as *mut T, b as *mut T); let r = p.read(); p.write(q.read()); q.write(r); } }
    }
    pub mod marker {
        pub trait Send {} impl<T> Send for T {}
        pub trait Sync {} impl<T> Sync for T {}
        pub trait Unpin {} impl<T> Unpin for T {}
        pub struct PhantomData<T>;
        impl<T> Clone for PhantomData<T> { fn clone(&self) -> Self { PhantomData } } impl<T> Copy for PhantomData<T> {}
    }
    pub mod ops {}
    pub mod fmt { pub trait Debug {} impl<T> Debug for T {} pub trait Display {} impl<T> Display for T {} }
    pub mod default {
        pub trait Default { fn default() -> Self; }
        macro_rules! d { ($($t:ty = $e:expr),*) => { $(impl Default for $t { fn default() -> $t { $e } })* } }
        d!(i8 = 0, i16 = 0, i32 = 0, i64 = 0, isize = 0, u8 = 0, u16 = 0, u32 = 0, u64 = 0, usize = 0, bool = false, () = (), char = '\0');
    }
    pub mod convert {
        pub trait From<T> { fn from(x: T) -> Self; } impl<T> From<T> for T { fn from(x: T) -> T { x } }
        pub trait Into<T> { fn into(self) -> T; } impl<T, U: From<T>> Into<U> for T { fn into(self) -> U { U::from(self) } }
    }
    pub mod ptr { pub fn null<T>() -> *const T { 0usize as *const T } pub fn null_mut<T>() -> *mut T { 0usize as *mut T } pub fn read<T>(p: *const T) -> T { unsafe { p.read() } } }
    pub mod process { extern "C" { fn exit(c: i32) -> !; } pub fn exit_(c: i32) -> ! { unsafe { exit(c) } } }
}
