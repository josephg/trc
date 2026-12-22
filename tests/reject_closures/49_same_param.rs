// E0415: two parameters of a closure have one name
fn main() {
    let f = |x: i64, (y, x): (i64, i64)| 1;
    f(1, (2, 3));
}
