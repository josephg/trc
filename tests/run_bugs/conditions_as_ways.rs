// edition: 2024
struct D(u8, bool); impl Drop for D { fn drop(&mut self) { print!("d{} ", self.0) } }
fn t(n: u8, b: bool) -> D { print!("t{n} "); D(n, b) }
fn f(a: bool, b: bool, c: bool) {
    if t(1, a).1 || t(2, b).1 && t(3, c).1 { print!("A") } else { print!("B") }
    if !(t(1, a).1 && t(2, b).1) || !t(3, c).1 { print!("A") } else { print!("B") }
    if !(t(1, a).1 || !(t(2, b).1 && !t(3, c).1)) { print!("A") } else { print!("B") }
    if let D(_, x) = t(9, a) && (x || t(1, b).1) && !(t(2, c).1 || x) { print!("A{x}") } else { print!("B") }
    let mut n = 0; while !(n > 2 || t(1, a).1 && t(2, b).1) { n += 1; print!("w") }
    match n { _ if t(4, b).1 || t(5, c).1 => print!("g"), _ if !(t(6, a).1 && t(7, c).1) => print!("h"), _ => print!("i") }
    println!();
}
fn c(b: bool) -> i32 { let x; if !(b && { x = 3; true }) { return 0; } x }
fn o(b: bool) -> i32 { let x; if !b || { x = 4; x == 2 } { return 9; } x }
fn r(b: bool) -> i32 { if b || return 5 { 1 } else { 2 } }
fn main() { for i in 0..8 { f(i & 1 != 0, i & 2 != 0, i & 4 != 0) } println!("{} {} {} {} {}", c(true), c(false), o(true), r(true), r(false)); }
