//! What others can see: types without a path to them, what an impl says beyond its trait, pointers to C fns. And `return` of what never is.
#![warn(unnameable_types, refining_impl_trait, unreachable_code, improper_ctypes_definitions, missing_debug_implementations)]
#![allow(dead_code)]
macro_rules! early { () => { return 1 } }
use std::future::Future;
mod m {
    #[derive(Debug)] pub struct Seen(pub i32);
    #[derive(Debug)] pub struct Hid(pub i32);
    #[derive(Debug)] pub struct Again(pub i32);
    #[derive(Debug)] pub struct InBody(pub i32);
    pub struct NoDebug(pub i32);
    pub fn hidden() -> Hid { Hid(1) }
}
pub use m::Again;
pub fn get() -> m::Seen { let _ = m::InBody(1); let _ = m::NoDebug(1).0; let _ = m::hidden().0; m::Seen(1) }
pub fn again() -> Again { Again(1) }
pub trait Tr { fn a(&self) -> impl Iterator<Item = u32> + Send; fn b(&self) -> impl Sized + '_; fn c(&self) -> impl Future<Output = u32>; fn d(&self) -> Box<dyn Fn()>; fn e(&self) -> impl Copy; }
#[derive(Debug)] pub struct A;
impl Tr for A {
    fn a(&self) -> impl Send + Iterator<Item = u32> { 0..3 }
    fn b(&self) -> impl ?Sized + Sized + use<'_> { 1 }
    async fn c(&self) -> u32 { 1 }
    fn d(&self) -> Box<dyn Fn()> { Box::new(|| {}) }
    fn e(&self) -> u8 { 1 }
}
pub type Fine = extern "C" fn(*const u8, Option<&u8>) -> i32;
pub type Bad = Option<extern "C" fn(&[u8])>;
pub extern "C" fn opt<T>(_: &T) -> Option<&T> { None }
pub extern "C" fn wide<T: Send + ?Sized>(_: u8) -> Option<&'static T> { None }
fn r1(x: u32) -> u32 { return if x > 1 { return 3 } else { 4 }; }
fn r2() -> u32 { return loop { break 1 }; }
fn r3() -> u32 { return std::process::exit(1); }
fn r4() -> impl Fn() -> u32 { return || panic!(); }
fn r5(x: Option<u32>) -> Option<u32> { return Some(x?); }
fn r6(x: u32) -> u32 { return match x { 1 => return 2, _ => panic!() }; }
fn r7() -> u32 { return early!(); }
impl From<private::Told> for A { fn from(_: private::Told) -> A { A } }
mod private { pub struct Told; pub struct Untold; }
pub trait Less { fn f(&self) -> impl Ord + Send; fn g(&self) -> impl Eq; }
impl Less for A { fn f(&self) -> impl Eq + Ord { 1 } fn g(&self) -> impl Ord { 1 } }
