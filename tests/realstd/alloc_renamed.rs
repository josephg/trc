// `extern crate alloc` under another name leaves `alloc` to a module.
pub extern crate alloc as core_alloc;
mod alloc { pub trait Alloc { fn n(&self) -> u8 { 5 } } impl Alloc for u8 {} pub struct E; }
use core_alloc::vec::Vec as W;
pub use alloc::E;
mod tests { use super::*; pub fn t() { use alloc::Alloc; println!("{} {}", 3u8.n(), W::<u8>::new().len()); let _ = E; } }
fn main() { tests::t() }
