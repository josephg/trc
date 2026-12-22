// E0277: a closure is not Clone if a captured value is not
struct S(i64);
fn dup<F: Fn() -> i64 + Clone>(f: F) -> i64 {
    f.clone()()
}
fn get(s: &S) -> i64 {
    s.0
}
fn main() {
    let s = S(1);
    let f = move || get(&s);
    dup(f);
}
