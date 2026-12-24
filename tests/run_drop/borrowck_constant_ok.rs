// What the borrow checker has to accept.
struct P { a: String, v: Vec<String> }
struct D { s: String }
impl Drop for D { fn drop(&mut self) {} }
static S: String = String::new();
fn yes<T>(_: &T) -> bool { false }
fn main() {
const N: usize = { let mut x = 1; while x < 9 { x += 1; } let y; if x == 3 { y = 1; } else { y = 2; } x + y }; const fn g<const K: usize>() -> usize { const { let mut z = K; z += 1; z } } static T: [usize; 2] = [N, { let a = (1, 2); let (b, _) = a; b + a.1 }]; let n = g::<3>() + T[0]; trait Q { const C: usize = { let mut k = 1; k += 1; k }; } impl Q for D {} let m = <D as Q>::C;
println!("done");
}
