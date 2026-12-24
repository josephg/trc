// Fns that call each other in circles: c only b, b also a, and a then c once more, which is in the circle of a by way of b.
fn a(n: u32) -> u32 { if n == 0 { return 1; } b(n - 1) + c(n - 1) }
fn b(n: u32) -> u32 { if n == 0 { return 2; } c(n - 1) + a(n - 1) }
fn c(n: u32) -> u32 { if n == 0 { return 3; } b(n - 1) }
fn main() { println!("{} {} {}", a(5), b(5), c(5)); }
