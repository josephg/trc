fn f<F: FnOnce()>(g: F) { g();
 g(); //~ use of moved value
}
fn main() {}
