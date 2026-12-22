// E0308: the body has another type than the annotated result
fn main() {
    let f = |a: i64| -> bool { a };
    f(1);
}
