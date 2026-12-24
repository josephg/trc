// Attributes of tools that the crate names itself.
#![feature(register_tool)]
#![register_attribute_tool(foo)]
#![register_lint_tool(bar)]
#[foo::a]
#[allow(bar::b)]
fn main() { println!("ok"); }
