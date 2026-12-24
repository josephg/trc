#![feature(coroutines, coroutine_trait, stmt_expr_attributes)]
fn f<T: Unpin>(_: T) {}
fn main() { f(#[coroutine] static || { yield 1; }); }
