#[derive(PartialEq, Eq)] struct S<T: ?Sized>(T);
const A: &S<[u8]> = &S([1u8, 2]);
fn f(x: &S<[u8]>) -> u8 { match x { A => 1, _ => 0 } }
fn main() { f(A); }
