#![feature(coroutines, coroutine_trait, stmt_expr_attributes)]
use std::ops::Coroutine;
fn f() -> impl Coroutine<Yield = u32, Return = ()> { #[coroutine] || { yield "a"; } }
fn main() { f(); }
