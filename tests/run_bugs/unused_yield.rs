// Must the value of a `yield` be used? Its type is not known yet here, and then has no place in the table of types that was read: found by tests/asserts.sh.
#![feature(coroutine_trait, coroutines, stmt_expr_attributes)]
#![allow(unused_braces)]
#![warn(unused_must_use)]
use std::ops::Coroutine;
use std::pin::Pin;

fn main() {
    let mut x = #[coroutine] |_| {
        while let Some(_) = (yield) {}
        {{yield}};
    };
    println!("{:?}", Pin::new(&mut x).resume(Some(5)));
}
