#![feature(coroutines, stmt_expr_attributes)]
fn main() { let _f = #[coroutine] |a: u8, b: u8| { yield a + b; }; }
