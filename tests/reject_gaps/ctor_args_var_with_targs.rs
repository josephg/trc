// rustc: error[E0109]: type arguments are not allowed on local variable
fn main() { let c = 4; c::<u8>; }
