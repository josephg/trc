fn f(s: &str) { let _ = (s, "a)", 1]; } //~ ERROR
fn main() { f("(") }
