fn f<T: Copy>(t: T) {}
fn main() {
    let mut x = 1u8;
    f(&mut x);
}
