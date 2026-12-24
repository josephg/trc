struct P { a: String, v: Vec<String> }
struct D { s: String }
impl Drop for D { fn drop(&mut self) {} }
static S: String = String::new();
fn yes<T>(_: &T) -> bool { false }
fn main() {
let n = const { let x: usize;
x + 1 }; //~ used binding `x` isn't initialized
}
