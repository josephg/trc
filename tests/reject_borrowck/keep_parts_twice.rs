struct P { a: String, v: Vec<String> }
struct D { s: String }
impl Drop for D { fn drop(&mut self) {} }
static S: String = String::new();
fn yes<T>(_: &T) -> bool { false }
fn main() {
struct N { a: u8, b: u8 } let a = 1;
N { a, .. } = N { a: 2, b: 3 }; //~ cannot assign twice to immutable variable `a`
}
