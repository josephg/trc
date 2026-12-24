struct P { a: String, v: Vec<String> }
struct D { s: String }
impl Drop for D { fn drop(&mut self) {} }
static S: String = String::new();
fn yes<T>(_: &T) -> bool { false }
fn main() {
let r = std::rc::Rc::new(String::new());
let x = *r; //~ cannot move out
}
