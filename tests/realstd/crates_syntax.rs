// Small things that crates.io crates do and that were missing: macros, attributes, names.
// raw capture
mod m0 {
    pub fn main() { let r#in = 5; let r#type = "x"; println!("a {in} {type:?} {in:>4}"); let r#fn = 2; println!("{}", format!("{fn}")); }
}
// as $ty <<
mod m1 {
    macro_rules! m { ($t:ty, $f:ident, $u:ident) => { fn $f(p: u32) -> $t { let s = ((1 as $t << p) as f64); let _ = s; if 1 as $t < 2 { 1 as $t << p } else { 0 } } } } m!(u32, a, u32); m!(u64, b, u64); pub fn main() { println!("{} {}", a(3), b(40)); }
}
// use core that is a module
mod m2 {
    mod core { pub fn x() -> u8 { 3 } } mod alloc { pub struct A; } mod q { pub mod r { use super::super::{alloc, core}; pub fn f() -> u8 { let _ = alloc::A; core::x() } } } pub fn main() { println!("{}", q::r::f()); }
}
// cfg any of nothing
mod m3 {
    macro_rules! m { ($(($e:expr, $i:ident)),*) => { #[cfg(any($(target_os = $e),*))] fn imp() -> u8 { 1 } #[cfg(not(any($(target_os = $e),*)))] fn imp() -> u8 { 1 } } } m!(("macos", macos), ("linux", linux)); pub fn main() { println!("{}", imp()); }
}
// removed match arm
mod m4 {
    fn f(x: Option<u8>) -> u8 { match x { Some(r) => return r, #[cfg(all())] None => {} #[cfg(not(all()))] None => 5, } #[cfg(all())] { 7 } } pub fn main() { println!("{}", f(None)); }
}
// path mod in a fn
mod m5 {
    macro_rules! de { ($n:ident) => { enum K { V4, V6 } impl K { fn g(&self) -> u8 { match self { K::V4 => 4, K::V6 => 6 } } } struct $n; impl $n { fn h() -> u8 { K::V4.g() + K::V6.g() } } $n::h() } } fn a() -> u8 { de! { Vis } } pub fn main() { println!("{}", { a() }); }
}
// docs in macro items with cfg
mod m6 {
    macro_rules! f { ($(#[$o:meta])* pub struct $n:ident: $t:ty { $($(#[$i:meta])* const $f:ident = $v:expr;)* }) => { $(#[$o])* pub struct $n($t); impl $n { $($(#[$i])* pub const $f: $n = $n($v);)* } } }
    f! { /// x
     pub struct A: u32 { /** one */ const X = 1; #[cfg(all())] /** two */ const Y = 2; #[cfg(any())] /** no */ const Z = zz; } } pub fn main() { println!("{}", A::X.0 + A::Y.0); }
}
// a type called as a macro
mod m7 {
    macro_rules! k { ($i:ident) => { pub struct $i { pub s: u8 } pub fn $i(s: u8) -> $i { $i { s } } impl $i { pub fn n() -> &'static str { stringify!($i) } } } } mod kw { k!(concat); k!(env); k!(include_str); } pub fn main() { println!("{} {}", kw::concat(3).s, kw::env::n()); println!(concat!("a", "b", "{}"), kw::include_str(1).s); }
}
// match arm of cfg before a tail block
mod m8 {
    enum E { A } fn f(r: Option<Result<u8, E>>) -> Result<u8, E> { match r { Some(r) => return r, #[cfg(all())] None => {} #[cfg(not(all()))] None => Err(E::A), } #[cfg(all())] { Err(E::A) } } pub fn main() { println!("{}", f(None).is_err()); }
}
// type in cfg_if inside cfg_if
mod m9 {
    macro_rules! ci { (@i $($t:tt)*) => { $($t)* }; } ci! { @i ci! { @i #[cfg(any())] compile_error!("a"); type T = (); } } mod c { macro_rules! n { ($m:ident) => { pub mod $m { pub struct I; } } } n!(a); n!(b); #[cfg(any())] type T = (a::I,); #[cfg(not(any()))] pub type T = (a::I, b::I); } pub fn main() { let _: T = (); let _: c::T = (c::a::I, c::b::I); println!("k"); }
}
// use of a macro inside itself (ahash)
mod m10 {
    mod z { #[macro_export] macro_rules! tr { ($e:expr) => { $e + 1 } } } mod o { #[allow(unused)] use crate::tr; #[cfg(all())] #[inline(always)] pub fn f(a: i32) -> i32 { unsafe { #[cfg(any())] use core::nope::*; #[cfg(all())] use core::cmp::*; tr!(max(tr!(a), tr!(2))) } } } pub fn main() { println!("{}", o::f(3)); }
}
// use super::super::{alloc, core}
mod m11 {
    extern crate alloc; extern crate core; mod e { mod b { use core::cmp::max; use super::super::alloc::vec::Vec as V; use super::super::{alloc, core}; pub fn f() -> usize { let v: V<u8> = alloc::vec![1, 2]; core::cmp::min(max(v.len(), 1), 9) } } pub use b::f; } pub fn main() { println!("{}", e::f()); }
}
// cfg of macro parts any
mod m12 {
    macro_rules! b { ($(($e:expr, $i:ident)),*) => { #[cfg(any($(target_os = $e),*))] fn imp() -> i32 { $( #[cfg(target_os = $e)] use std::os::$i::fs::MetadataExt as _; )* 1 } #[cfg(not(any($(target_os = $e),*)))] fn imp() -> i32 { 1 } } } pub fn main() { b![("macos", macos), ("linux", linux)]; println!("{}", imp()); }
}
// cfg removes an element in a macro's fn
mod m13 {
    macro_rules! bf { ($(#[$o:meta])* pub struct $n:ident: $t:ty { $($(#[$i:meta])* $f:ident;)* }) => { $(#[$o])* pub struct $n($t); impl $n { const A: &'static [(&'static str, $t)] = &[$( $(#[$i])* (stringify!($f), $f as $t) ),*]; fn m() -> usize { let v = [$( $(#[$i])* { stringify!($f) } ),*]; v.len() } } } } const X: i32 = 1; const Y: i32 = 2;
    bf! { /// d
     #[cfg_attr(any(), doc(x))] pub struct F: i64 { /// x
     X; #[cfg(any())] #[doc = "k"] Z; Y; } } pub fn main() { println!("{:?} {}", F::A, F::m()); let _ = F(1); }
}
// item by macro in fn with nested items
mod m14 {
    macro_rules! vk { ($n:ident ($($v:ident; $b:expr, $i:expr),*) $m:expr) => { enum $n { $($v),* } impl $n { fn f(k: u8) -> Self { match k { $($i => $n::$v,)* _ => panic!($m) } } } } } macro_rules! de { ($a:ident $n:ident ($($v:ident; $b:expr; $i:expr),*) $m:expr, $d:expr) => { vk! { $n ($($v; $b, $i),*) $m } struct Ev; impl Ev { fn g(&self, x: u8) -> u8 { match $n::f(x) { $($n::$v => $i + 10),* } } } Ev.g($d) } } fn f(x: bool) -> u8 { if x { 3 } else { use std::net::IpAddr; let _: Option<IpAddr> = None; de! { IpAddr K (V4; b"V4"; 0, V6; b"V6"; 1) "no", 1 } } } pub fn main() { println!("{} {}", f(true), f(false)); }
}
// fields through paths of extern and a where
mod m15 {
    pub mod wc { pub trait Rt { type Abi; } pub type AbiType<T> = <T as Rt>::Abi; impl Rt for u8 { type Abi = i32; } } #[repr(C)] pub struct V<T> where T: wc::Rt + 'static, { pub v: unsafe extern "system" fn(this: *mut ::core::ffi::c_void, r__: *mut wc::AbiType<T>) -> i32, pub t: ::core::marker::PhantomData<T>, } extern "system" fn f(_: *mut std::ffi::c_void, r: *mut i32) -> i32 { unsafe { *r + 1 } } pub fn main() { let v = V::<u8> { v: f, t: std::marker::PhantomData }; println!("{}", unsafe { (v.v)(std::ptr::null_mut(), &mut 4) }); }
}
mod m16 {
    pub struct V<T> where T: 'static, { pub v: unsafe extern "system" fn(r: *mut T) -> i32, pub t: T, } pub fn main() { println!("a"); }
}
// custom keyword named like a macro
mod m17 {
    macro_rules! ck { ($ident:ident) => { #[allow(non_camel_case_types)] pub struct $ident { pub span: u8 } #[doc(hidden)] #[allow(dead_code, non_snake_case)] pub fn $ident<S: Into<u8>>(span: S) -> $ident { $ident { span: Into::into(span) } } const _: () = { impl Default for $ident { fn default() -> Self { $ident { span: 0 } } } ck!(@f $ident); impl $ident { pub fn n() -> &'static str { stringify!($ident) } } }; }; (@f $ident:ident) => { impl Clone for $ident { fn clone(&self) -> Self { *self } } impl Copy for $ident {} }; } mod kw { ck!(concat); ck!(env); ck!(include); ck!(include_str); ck!(stringify); } pub fn main() { println!("{}", kw::concat::default().clone().span + kw::stringify(3).span); }
}
// attribute macro by crate path
mod m18 {
    mod x { macro_rules! mv { ($($t:tt)*) => { 3 } } pub(crate) use mv; } pub fn main() { println!("{}", x::mv!(a b)); }
}
mod m19 {
    pub mod p { pub use std::concat; pub use std::stringify; } macro_rules! ck { ($i:ident) => { pub struct $i; impl $i { pub fn d() -> &'static str { super::p::concat!("`", super::p::stringify!($i), "`") } } } } mod kw { ck!(foo); } pub fn main() { println!("{}", kw::foo::d()); }
}
mod m20 {
    pub mod p { pub use std::concat; pub use std::stringify; } macro_rules! ck { ($i:ident) => { pub struct $i; impl $i { pub fn d() -> &'static str { super::p::concat!("`", super::p::stringify!($i), "`") } } } } mod kw { ck!(concat); ck!(stringify); ck!(include_str); } pub fn main() { println!("{}", kw::concat::d()); }
}
mod m21 {
    fn f(x: &str) {} macro_rules! ck { ($i:ident) => { pub fn $i() { super::f(stringify!($i)); super::f(concat!("`", stringify!($i), "`")) } } } mod kw { ck!(concat); } pub fn main() { kw::concat(); println!("{}", 1); }
}
mod m22 {
    macro_rules! b { ($(($e:expr, $i:ident)),*) => { #[cfg(any($(target_os = $e),*))] fn imp() -> i32 { 1 } #[cfg(all($(not(target_os = $e)),*))] fn imp() -> i32 { 1 } } } b! { ("bitrig", bitrig), ("macos", macos), ("openbsd", openbsd) } pub fn main() { println!("{}", imp()); }
}
fn main() { m0::main(); m1::main(); m2::main(); m3::main(); m4::main(); m5::main(); m6::main(); m7::main(); m8::main(); m9::main(); m10::main(); m11::main(); m12::main(); m13::main(); m14::main(); m15::main(); m16::main(); m17::main(); m18::main(); m19::main(); m20::main(); m21::main(); m22::main(); }
