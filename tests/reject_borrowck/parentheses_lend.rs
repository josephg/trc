// E0506
// Parentheses around a place make no value of it.
fn main() {
    let mut v = 1;
    let r = &((v));
    v = 2; //~ ERROR
    println!("{}", r);
}
