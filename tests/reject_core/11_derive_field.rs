struct S;
#[derive(PartialEq)] struct T(S);
fn main() { let _ = T(S) == T(S); }
