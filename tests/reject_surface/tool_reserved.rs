#![feature(register_tool)]
#![register_tool(clippy)]
#![register_tool(rustc)] //~ ERROR tool name `rustc` is reserved
fn main() {}
