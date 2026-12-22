// E0308: `return` and the tail of a closure have different types
fn main() {
    let f = |x: i64| {
        if x > 1 {
            return true;
        }
        x
    };
    f(1);
}
