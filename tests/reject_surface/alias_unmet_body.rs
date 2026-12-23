struct A;
type U = <A as Iterator>::Item;
fn main() { let _: Option<U> = None; }
