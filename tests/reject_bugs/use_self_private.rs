// The enum itself is only for `facade`.
mod facade { mod inner { pub(super) enum E { A, B(u8) } } pub use self::inner::E::{self}; }
fn main() { let _ = facade::E::A; }
