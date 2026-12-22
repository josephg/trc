trait B {}
struct W<T: B>(T);
fn main() {
    let x = W(1u8);
}
