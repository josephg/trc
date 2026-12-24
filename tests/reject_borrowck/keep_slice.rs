struct P { a: String, v: Vec<String> }
struct D { s: String }
impl Drop for D { fn drop(&mut self) {} }
static S: String = String::new();
fn yes<T>(_: &T) -> bool { false }
fn main() {
let a = [String::new()]; let s = &a[..];
let x = s[0]; //~ cannot move out
}
