#![feature(explicit_tail_calls)]
// A feature says nothing of what is no Rust at all.
#[cfg(any())]
fn f() {
    let x = ; //~ ERROR
}
fn main() {}
