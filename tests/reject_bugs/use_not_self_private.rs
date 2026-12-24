// Without the `self` the `use` on the way counts.
mod facade { mod inner { mod deep { pub enum E { A, B(u8) } } pub(super) use deep::E; } pub use self::inner::E; }
fn main() { let _ = facade::E::A; }
