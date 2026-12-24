#![deny(path_statements)]
fn main() {
    let x = String::new();
    x; //~ ERROR
}
