struct P { a: String, b: String }
fn f(p: P) { drop(p.a);
 g(&p); //~ borrow of partially moved value
}
fn g(_: &P) {}
fn main() {}
