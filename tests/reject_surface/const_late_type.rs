// The type of a literal is known behind the operation that overflows.
fn main() { let _x = A; }
const A: i32 = [1 << 40, 1i32][1]; //~ ERROR overflow
