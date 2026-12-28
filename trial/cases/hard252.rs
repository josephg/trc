use lab::*; struct P { a: String, b: String }
fn main() { let p = P { a: String::from("a"), b: String::from("bb") }; let f = || { let g = || p.b.len(); g() + p.a.len() }; show!(f()); let h = move || { let k = move || p.a; k() }; show!(h()); }
