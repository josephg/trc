struct P { a: String, v: Vec<String> }
struct D { s: String }
impl Drop for D { fn drop(&mut self) {} }
static S: String = String::new();
fn yes<T>(_: &T) -> bool { false }
fn main() {
const N: usize = { let x = 1;
x = 2; //~ cannot assign twice to immutable variable `x`
x }; let n = N;
}
