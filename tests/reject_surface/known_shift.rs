fn far(x: i32) -> i32 { x << 32 } //~ ERROR
fn main() { far(1); }
