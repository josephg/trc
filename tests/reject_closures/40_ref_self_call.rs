fn main() {
    let f = |x: i64| if x > 0 { f(x - 1) } else { 0 };
}
