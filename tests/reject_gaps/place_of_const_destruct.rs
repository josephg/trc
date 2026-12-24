#![feature(const_trait_impl, const_destruct)]
use std::marker::Destruct;

const fn take<T: [const] Destruct>(_: T) {}

struct Plain;
struct Dropped;

impl Drop for Dropped {
    fn drop(&mut self) {}
}

struct Around(#[allow(unused)] Dropped);

const A: () = take(Plain);
const B: () = take((1, Plain));
const C: () = take(
    Around(Dropped), //~ ERROR
);

fn main() {}
