fn f(m: &mut i32) { let a = m; *a = 1;
 *m = 2; //~ use of moved value
}
fn main() {}
