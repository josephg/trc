// What the borrow checker has to accept.
struct P { a: String, v: Vec<String> }
struct D { s: String }
impl Drop for D { fn drop(&mut self) {} }
static S: String = String::new();
fn yes<T>(_: &T) -> bool { false }
fn main() {
let mut l = vec![1, 2]; match Some(&mut l) { Some(v) if { let n = v.len(); n > 5 } => v.clear(), Some(v) if v.iter().any(|x| *x == 1) => { v.push(3); } _ => {} } match Some(String::new()) { Some(s) if s.is_empty() && { let t = &s; t.len() == 0 } => drop(s), _ => {} } let c = std::cell::Cell::new(1); match 1 { x if { c.set(x); let mut y = x; y += 1; y > 7 } => {} _ => {} }
println!("done");
}
