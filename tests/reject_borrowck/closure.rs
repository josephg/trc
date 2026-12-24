fn f(s: String) { let c = move || s.len(); c();
 println!("{}", s); //~ borrow of moved value
}
fn main() {}
