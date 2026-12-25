// An alias that is not well-formed is an error where it is used.
type Fails = [u8; 0 - 1];
fn first(_: Fails) {} //~ ERROR
fn main() {}
