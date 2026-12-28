#![feature(explicit_tail_calls)]
// This syntax needs another feature than the one that is there.
#[cfg(any())]
struct S {
    unsafe a: u8, //~ ERROR
}
fn main() {}
