// E0308: a fn pointer is called with a wrong argument
fn g(x: i64) -> i64 {
    x
}
fn main() {
    let f: fn(i64) -> i64 = g;
    f(b'a');
}
