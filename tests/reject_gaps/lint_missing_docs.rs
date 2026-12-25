//! What others can see needs documentation, what they cannot see needs none.
#![deny(missing_docs)]
#![allow(dead_code, non_local_definitions)]

pub struct S { //~ ERROR missing documentation for a struct
    pub seen: u8, //~ ERROR missing documentation for a struct field
    private: u8,
    pub(crate) here: u8,
}
/// A type.
pub struct T(pub u8);
impl T {
    pub fn new() -> T { T(1) } //~ ERROR missing documentation for an associated function
    pub const fn get(&self) -> u8 { self.0 } //~ ERROR missing documentation for a method
    pub const C: u8 = 1; //~ ERROR missing documentation for an associated constant
    fn private(&self) {}
    #[allow(missing_docs)]
    pub fn quiet() {}
}
impl Clone for T {
    fn clone(&self) -> T { T(self.0) }
}
/// An enum.
pub enum E {
    A, //~ ERROR missing documentation for a variant
    /// Another.
    #[allow(unused)]
    B {
        x: u8, //~ ERROR missing documentation for a struct field
    },
}
/// A trait.
pub trait Tr {
    type X; //~ ERROR missing documentation for an associated type
    const N: u8 = 1; //~ ERROR missing documentation for an associated constant
    /// With text.
    fn f(&self);
    fn g(&self) { fn inner() {} } //~ ERROR missing documentation for a method
}
mod private {
    pub fn unseen() -> super::Named { super::Named }
    pub fn given() {} //~ ERROR missing documentation for a function
    pub struct Returned;
}
pub use private::given;
struct Named;
/// Its result cannot be named, so nobody looks for its documentation.
pub fn returned() -> private::Returned { private::Returned }
#[doc(hidden)]
pub mod hidden {
    pub fn f() {}
    pub mod inner { pub struct S { pub x: u8 } }
}
#[doc = "Text."]
pub static TEXT: u8 = 1;
pub static OTHER: u8 = 1; //~ ERROR missing documentation for a static
#[macro_export]
macro_rules! shared { () => {} } //~ ERROR missing documentation for a macro
macro_rules! unshared { () => {} }
extern "C" {
    pub fn foreign(); //~ ERROR missing documentation for a function
}
pub type Alias = u8; //~ ERROR missing documentation for a type alias
#[cfg(any())]
pub fn cut_out() {}
fn main() { unshared!(); }
