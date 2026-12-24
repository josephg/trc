struct P { a: String, v: Vec<String> }
struct D { s: String }
impl Drop for D { fn drop(&mut self) {} }
static S: String = String::new();
fn yes<T>(_: &T) -> bool { false }
fn main() {
let mut p = P { a: String::new(), v: vec![] }; let r = &p;
let x = r.a; //~ cannot move out
}
