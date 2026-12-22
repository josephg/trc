// E0308: a closure with captures is no fn pointer
fn main() {
    let k = 1i64;
    let f: fn(i64) -> i64 = |x| x + k;
    f(1);
}
