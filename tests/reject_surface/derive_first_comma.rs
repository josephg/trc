#[derive(, Clone)] //~ ERROR
struct S;
fn main() { let _ = S; }
