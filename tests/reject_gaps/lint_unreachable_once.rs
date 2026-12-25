// Of all that is behind one end only the first statement is told.
#![deny(unreachable_code)]
#![allow(clippy::all)]

fn a() {
    return;
    println!("a"); //~ ERROR unreachable statement
    println!("b");
    println!("c");
}

fn main() {
    a();
}
