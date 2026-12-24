struct P { a: String, b: String, c: u8 }
fn f(p: P) -> P { let q = P { a: String::new(), ..p }; drop(p.a);
 drop(p.b); //~ use of moved value
 q }
fn main() {}
