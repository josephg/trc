// A `use` with the name of a tool: what is no module, or has no attribute of the tool beside it, hides nothing.
mod other { pub mod clippy { pub fn all() -> u8 { 1 } } pub fn rustfmt() -> u8 { 2 } }
use other::clippy;
use other::rustfmt;
#[rustfmt::skip]
fn a() -> u8 { clippy::all() }
#[allow(clippy::all)]
fn main() { println!("{} {}", a(), rustfmt()); }
