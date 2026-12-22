mod m { macro_rules! f { () => { 1 } } pub use f; }
fn main() { let _x = m::f!(); }
