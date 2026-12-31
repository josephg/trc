// What the head of a `for` borrows is dropped when the loop ends, before the variables of the block that it is the value of.
struct D(&'static str); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0) } }
impl D { fn all(&self) -> Vec<u8> { vec![1, 2] } }
fn braces() { let _local = D("local"); for x in { D("head").all().clone() } { println!("in the loop {x}"); } }
fn plain() { let _local = D("local"); for x in D("head").all().clone() { println!("in the loop {x}"); } }
fn matched() { let _local = D("local"); match { D("head").all().len() } { n => println!("arm {n}") } }
fn main() { braces(); plain(); matched(); }
