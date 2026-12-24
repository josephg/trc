#![deny(unused_comparisons)]
fn main() {
    let mut i = 100;
    while 0 <= i { //~ ERROR
        i -= 1;
        if i == [0u8].len() { break; }
    }
}
