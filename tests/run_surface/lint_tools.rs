#![feature(register_tool)]
#![register_tool(both)]
#![cfg_attr(all(), register_lint_tool(lints, others))]
#![warn(both::one, lints::two)]
#[allow(others::three, clippy::all)]
fn main() {}
