use std::ops::ControlFlow; fn f(x: ControlFlow<u8, u8>) -> ControlFlow<u16, u8> {
    let y = x?;
    ControlFlow::Continue(y) } fn main() { f(ControlFlow::Break(1)); }
