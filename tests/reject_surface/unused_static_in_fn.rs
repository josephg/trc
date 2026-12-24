#![deny(dead_code)]
fn main() {
    static UNUSED: i32 = 2; //~ ERROR
}
