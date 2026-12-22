// E0275
#![recursion_limit = "2"]
fn require_send<T: Send>(_: T) {}
fn main() { let x = (1u8,); require_send(move || { drop(x); }); }
