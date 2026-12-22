struct N;
fn f<T: Copy>(t: T) {}
fn main() {
    f((1u8, [N]));
}
