// E0605: a closure with captures cannot be cast to a fn pointer
fn main() {
    let k = 1i64;
    let f = |x: i64| x + k;
    (f as fn(i64) -> i64)(1);
}
