struct P { a: String, v: Vec<String> }
struct D { s: String }
impl Drop for D { fn drop(&mut self) {} }
static S: String = String::new();
fn yes<T>(_: &T) -> bool { false }
fn main() {
let mut s = String::new(); let m = &mut s; let r = &m;
let c = || { //~ cannot borrow `**r` as mutable, as it is behind a `&` reference
**r = String::new(); };
}
