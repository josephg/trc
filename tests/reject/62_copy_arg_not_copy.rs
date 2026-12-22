struct N;
#[derive(Clone, Copy)]
struct S<T>(T);
fn f<T: Copy>(t: T) {}
fn main() {
    f(S(N));
}
