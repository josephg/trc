//! The memory of the compiler: arrays that never move, that several threads fill, and that lie in an image as they are.
//! All that the compiler and its parts keep for the whole of a program is in these.
#![deny(unsafe_code)]

pub mod hash;
pub mod key;
#[expect(unsafe_code)]
pub mod memory;
#[expect(unsafe_code)]
pub mod plain;
pub mod stop;
#[expect(unsafe_code)]
pub mod told;
#[expect(unsafe_code)]
pub mod util;
#[expect(unsafe_code)]
pub mod zeroed;
