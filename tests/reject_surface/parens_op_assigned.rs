#![deny(unused_parens)]
fn main() {
    let mut a = 1;
    a += (a * 2); //~ ERROR
    println!("{a}");
}
