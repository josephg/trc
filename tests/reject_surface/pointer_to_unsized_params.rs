#![feature(fn_traits, unboxed_closures)]
// A pointer to a fn that has a parameter without a size, which only another crate may declare.
fn main() {
    <dyn FnOnce() as FnOnce<()>>::call_once as extern "rust-call" fn(dyn FnOnce(), ()); //~ ERROR
}
