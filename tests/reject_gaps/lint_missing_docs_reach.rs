//! What other crates cannot name needs no documentation, whatever a private module gives on.
#![crate_type = "lib"]
#![deny(missing_docs)]
mod private {
    mod deep {
        pub fn enable() {}
    }
    pub use self::deep::enable;
    pub struct Error;
    impl Error { pub fn new() {} }
}
mod given {
    pub fn here() {} //~ ERROR missing documentation for a function
    pub fn not_here() {}
    pub(crate) fn inside() {}
}
pub use given::here;
mod all {
    pub struct Both; //~ ERROR missing documentation for a struct
    impl Both { pub fn new() {} } //~ ERROR missing documentation for an associated function
    struct Own;
}
pub use all::*;
mod hidden {
    pub struct Shadowed;
    impl Shadowed { pub fn f(&self) {} }
}
/// Hides the type, but not its constructor.
mod shadow { mod Shadowed {} pub use super::hidden::*; }
pub use shadow::*;
mod Shadowed {}
/// Documented.
pub enum Error { /** One. */ A }
#[doc(hidden)]
impl Error { #[deprecated] pub fn hidden() {} }
