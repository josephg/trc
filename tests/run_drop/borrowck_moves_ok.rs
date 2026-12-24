// What the borrow checker has to accept.
struct P { a: String, v: Vec<String> }
struct D { s: String }
impl Drop for D { fn drop(&mut self) {} }
static S: String = String::new();
fn yes<T>(_: &T) -> bool { false }
fn main() {
let mut p = P { a: String::new(), v: vec![] }; let b = Box::new((String::new(), 1)); let x = b.0; let y = b.1; let P { a, .. } = p; let [c, d] = [a, x]; let v = p.v; for mut s in v { s.push('a'); } let n = &mut 1; let k = *n; let r = &&k; let j = **r; loop { let a @ (b, _) = (1, 2); let q @ Some(_) = Some(c) else { return }; drop(q); break; }
println!("done");
}
