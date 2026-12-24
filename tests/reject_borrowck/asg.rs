fn f(b: bool) { let s = String::new(); let t; t = s;
 drop(s); //~ use of moved value
 drop(t); let _ = b; }
fn main() {}
