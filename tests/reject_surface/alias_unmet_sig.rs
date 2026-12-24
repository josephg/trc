struct A;
type U = <A as Iterator>::Item;
type V = Vec<U>;
fn f(_: V) {}
fn main() {}
