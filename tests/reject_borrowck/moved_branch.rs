fn f(s: String, b: bool) { if b { drop(s); }
 println!("{s}"); //~ borrow of moved value
}
fn main() {}
