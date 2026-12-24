fn f() { let c = |s: String| { drop(s);
 drop(s); //~ use of moved value
 }; c(String::new()); }
fn main() {}
