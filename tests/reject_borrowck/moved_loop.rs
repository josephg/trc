fn f(s: String) { loop {
 drop(s); //~ use of moved value
} }
fn main() {}
