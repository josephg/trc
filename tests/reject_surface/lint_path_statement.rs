#![deny(path_statements, unused_comparisons)]
fn main() {
    let x = 10;
    x; //~ ERROR
}
