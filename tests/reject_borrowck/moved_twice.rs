fn f(s: String) { drop(s);
 drop(s); //~ use of moved value
}
fn main() {}
