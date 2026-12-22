fn f() -> i64 {
    let g = |x: bool| {
        return x;
    };
    g(true)
}
fn main() {
    f();
}
