// An argument that the macro does not use is looked at, too: behind a block that a macro got a statement is over.
macro_rules! drops {
    ($a:expr) => { 1 };
}
macro_rules! m {
    ($a:expr) => { drops!(match 1 { 1 => $a * 3, _ => 2 }) }; //~ ERROR expected pattern, found `*`
}
fn main() {
    println!("{}", m!(if true { 5 } else { 6 }));
}
