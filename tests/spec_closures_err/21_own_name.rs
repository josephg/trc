// E0425: a closure cannot call itself by the name of its variable
fn main() {
    let f = |x: i64| -> i64 {
        if x == 0 {
            0
        } else {
            f(x - 1)
        }
    };
    f(1);
}
