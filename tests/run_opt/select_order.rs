// What the arm of a branch sets may read what the same arm sets before: `w = 0; x = w`. Without the pass `values` the second came first.
// tests/arms.py has many more, and does it without that pass.
mod one {
struct W(usize);
fn keep(b: usize, a: usize) -> Option<usize> {
    if b != a { Some(b) } else { None }
}
#[inline(never)]
fn step(a: usize, b: usize, out: &mut usize) {
    *out = match keep(b, a) { Some(_) => 2, None => W(0).0 };
}
pub fn main() {
    let mut x = 9;
    for b in [5, 1] { step(1, b, &mut x); println!("{x}"); }
}
}
mod two {
#[inline(never)]
fn step(v: usize, n: usize, a: usize, b: usize) -> usize {
    if v >= n { a } else { (n, b).1 }
}
pub fn main() {
    for v in [1, 5] { println!("{}", step(v, 3, 13, 2)); }
}
}
fn main() {
    one::main();
    two::main();
}
