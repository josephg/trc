fn part(x: i32) -> i32 { x / 0 } //~ ERROR
fn main() { part(1); }
