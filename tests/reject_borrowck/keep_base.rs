struct P { a: String, v: Vec<String> }
struct D { s: String }
impl Drop for D { fn drop(&mut self) {} }
static S: String = String::new();
fn yes<T>(_: &T) -> bool { false }
fn main() {
let d = D2 { s: String::new(), t: String::new() }; struct D2 { s: String, t: String } impl Drop for D2 { fn drop(&mut self) {} }
let e = D2 { s: String::new(), ..d }; //~ cannot move out
}
