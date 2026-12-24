struct P { a: String, v: Vec<String> }
struct D { s: String }
impl Drop for D { fn drop(&mut self) {} }
static S: String = String::new();
fn yes<T>(_: &T) -> bool { false }
fn main() {
const E: D = D { s: String::new() }; const fn f(d: D) -> usize { std::mem::forget(d); 1 }
static N: usize = f(*&E); //~ cannot move out
let n = N;
}
