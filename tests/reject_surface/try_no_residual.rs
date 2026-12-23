use std::ops::ControlFlow;
fn f(x: ControlFlow<u8, u8>) -> Option<u8> { x?; None }
fn main() { f(ControlFlow::Break(1)); }
