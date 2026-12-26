// The block of an argument keeps nothing for the `let`, also if a macro makes its end. We took the text between the
// call and what it made for a part of the initialiser and accepted this.
macro_rules! seven { () => { &seven() } }
fn seven() -> u32 { 7 }
fn same(x: &u32) -> &u32 { x }
fn main() { let a = same({ seven! {} }); println!("{}", a); }
