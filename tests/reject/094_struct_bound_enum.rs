trait B {}
enum W<T: B> {
    X(T),
    Y,
}
fn main() {
    let x = W::X(true);
}
