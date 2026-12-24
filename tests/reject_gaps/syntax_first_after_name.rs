// An error of syntax is told before one of names that comes earlier.
fn early() { missing(); }

struct Late { a: u32 b: u32 } //~ ERROR
fn main() {}
