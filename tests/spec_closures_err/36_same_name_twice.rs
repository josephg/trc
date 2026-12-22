// E0415: two parameters of a closure have one name
fn main() {
    let f = |a: i64, a: i64| 1;
    f(1, 2);
}
