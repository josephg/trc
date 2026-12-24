struct P { a: String, v: Vec<String> }
struct D { s: String }
impl Drop for D { fn drop(&mut self) {} }
static S: String = String::new();
fn yes<T>(_: &T) -> bool { false }
fn main() {
match Some(1) {
Some(mut n) if { n = 2; yes(&n) } => {} //~ cannot assign to `n`, as it is immutable for the pattern guard
_ => {} }
}
