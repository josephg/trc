// E0502
// An own operator with an assignment borrows its left side before it reads the right one.
fn main() {}
fn itself(mut s: String) { s += &s; } //~ ERROR
fn part(mut s: String) { s += s.trim(); } //~ ERROR
fn element(mut l: Vec<String>) { l[0] += &l[1].clone(); } //~ ERROR
fn changed(mut l: [String; 2]) { l[1] += { l = Default::default(); "" }; } //~ ERROR
