#[derive(Clone,, Copy)] //~ ERROR
struct S;
fn main() { let _ = S; }
