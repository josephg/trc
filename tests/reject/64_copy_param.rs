fn f<T: Copy>(t: T) {}
fn g<T: Clone>(t: T) {
    f(t);
}
fn main() {}
