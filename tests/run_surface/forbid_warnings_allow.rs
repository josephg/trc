#![forbid(warnings)]
// That `warnings` is forbidden is a reason to warn of the `allow`, not to reject it.
#[allow(unused_variables)]
fn main() { let x: (); println!("ok"); }
