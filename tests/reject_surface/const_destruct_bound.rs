#![feature(const_trait_impl, const_destruct)]
use std::marker::Destruct;
struct D;
impl Drop for D { fn drop(&mut self) {} }
const fn f<T: [const] Destruct>(_x: T) {}
const _: () = f(1);
const _: () = f(
    D); //~ ERROR the trait bound `D: const Destruct` is not satisfied
fn main() {}
