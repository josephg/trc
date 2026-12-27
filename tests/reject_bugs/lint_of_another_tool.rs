// A registered tool does not make other names tools, nor does one for attributes have lints, nor one behind a `cfg_attr` that does not hold.
#![feature(register_tool)]
#![register_tool(mine)]
#![register_attribute_tool(marks)]
#![cfg_attr(any(), register_tool(never))]
#![warn(mine::fine)]
#![warn(other::lint)] //~ ERROR
#[allow(marks::lint)] //~ ERROR
#[allow(never::lint)] //~ ERROR
fn main() {}
