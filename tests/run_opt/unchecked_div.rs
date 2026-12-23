// flags: -C overflow-checks=off
// Division still panics.
#[inline(never)] fn b<T>(x: T) -> T { x }
fn main() { let x = b(i32::MAX) + 1; let _ = x / b(-1); }
