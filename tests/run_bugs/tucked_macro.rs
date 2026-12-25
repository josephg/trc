// A `#[macro_export]` macro in the body of a fn or in a constant is one of the crate's root too.
fn before() -> i32 { five!() + crate::five!() }
fn holds() { #[macro_export] macro_rules! five { () => { 5 } } }
fn length(x: [u8; three!()]) -> usize { x.len() }
fn within(x: [u8; { #[macro_export] macro_rules! three { () => {{ 3 }} } three!() }]) -> usize { x.len() }
fn main() {
    holds();
    println!("{} {} {}", before(), length([0; 3]), within([0; 3]));
}
