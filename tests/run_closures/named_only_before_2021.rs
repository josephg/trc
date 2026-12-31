// edition: 2018
// Before edition 2021 a closure takes a variable that it only names, too.
struct D(i32); impl Drop for D { fn drop(&mut self) { print!("{} ", self.0); } } struct P { a: D, b: D, n: i32 }
fn main() { { let p = P { a: D(1), b: D(2), n: 1 }; { let f = move || { let _ = p; }; f(); } println!("wild"); } println!();
 { let p = P { a: D(1), b: D(2), n: 1 }; { let f = move || { let _ = p; }; } println!("wild"); } println!(); }
