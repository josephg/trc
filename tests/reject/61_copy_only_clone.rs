#[derive(Clone)]
struct S;
fn f<T: Copy>(t: T) {}
fn main() {
    f(S);
}
