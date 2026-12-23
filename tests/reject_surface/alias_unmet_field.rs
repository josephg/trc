struct A;
type U = <A as Iterator>::Item;
struct S { x: U }
fn main() {}
