trait B {}
struct W<T>(T)
where
    T: B;
struct V<T> {
    w: W<T>,
}
fn main() {}
