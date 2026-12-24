fn f(b: Box<String>) { let s = *b; drop(s);
 b.len(); //~ borrow of moved value
}
fn main() {}
