// An argument that the macro does not use is looked at, too: behind a block that a macro got a statement is over.
macro_rules! drops {
    ($a:expr) => { 1 };
}
macro_rules! m {
    ($a:block) => { drops!({ let b = 1; $a % 7 }) }; //~ ERROR expected expression, found `%`
}
fn main() {
    println!("{}", m!({ 5 }));
}
