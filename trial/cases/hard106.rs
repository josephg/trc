use lab::*; struct S { a: String, b: String }
fn main() { let s = S { a: String::from("a"), b: String::from("b") }; let t = match s { S { a, .. } => a }; show!(t, s.b); }
