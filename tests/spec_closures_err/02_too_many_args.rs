// E0057: a closure is called with too many arguments
fn main() {
    let k = 1i64;
    let f = || k;
    f(1);
}
