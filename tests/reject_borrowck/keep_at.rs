struct P { a: String, v: Vec<String> }
struct D { s: String }
impl Drop for D { fn drop(&mut self) {} }
static S: String = String::new();
fn yes<T>(_: &T) -> bool { false }
fn main() {
fn f() -> (String, String) { (String::new(), String::new()) }
let a @ (b, _) = f(); //~ use of moved value
}
