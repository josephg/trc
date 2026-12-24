struct P { a: String, b: String }
fn f(p: P) { drop(p.a); drop(p.b);
 let q = p; //~ use of partially moved value
}
fn main() {}
