// E0277: `Copy` of a generic type needs its argument to be `Copy`
#[derive(Clone, Copy)]
struct W<T>(T);
#[derive(Clone)]
struct C;
fn need<T: Copy>(t: T) {}
fn main() {
    need(W(C));
}
