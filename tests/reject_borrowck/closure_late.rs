fn f(s: String) { drop(s);
 let c = || s.len(); //~ borrow of moved value
 c(); }
fn main() {}
