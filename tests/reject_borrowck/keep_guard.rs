struct P { a: String, v: Vec<String> }
struct D { s: String }
impl Drop for D { fn drop(&mut self) {} }
static S: String = String::new();
fn yes<T>(_: &T) -> bool { false }
fn main() {
match Some(String::new()) {
Some(s) if { let t = s; yes(&t) } => {} //~ cannot move out of `s` in pattern guard
_ => {} }
}
