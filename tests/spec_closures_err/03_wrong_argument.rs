// E0308: an argument has another type than the annotated parameter
fn main() {
    let f = |a: i64| a;
    f(true);
}
