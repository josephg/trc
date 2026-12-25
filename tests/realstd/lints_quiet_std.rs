//! With `#![no_std]` an `extern crate std` is needed, and what is in a hidden module needs no documentation.
#![no_std]
#![deny(unused_extern_crates, missing_docs)]

extern crate std;

/// Its attribute is inside.
pub mod hidden {
    #![doc(hidden)]
    pub trait Undocumented {
        fn f(&self) -> u8;
    }
    impl Undocumented for u8 {
        fn f(&self) -> u8 {
            *self
        }
    }
}

fn main() {
    use hidden::Undocumented;
    std::println!("{}", 3u8.f());
}
