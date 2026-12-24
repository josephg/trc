#![deny(dead_code)]
static USED: i32 = 1;
static mut UNUSED: i32 = 2; //~ ERROR
fn main() { println!("{USED}"); }
