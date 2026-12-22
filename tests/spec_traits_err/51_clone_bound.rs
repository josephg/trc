// E0277: no `derive(Clone)` on the type
struct S;
fn twice<T: Clone>(t: &T) -> (T, T) {
    (t.clone(), t.clone())
}
fn main() {
    twice(&S);
}
