trait B {}
struct W<T: B>(*const T);
fn main() {
    let x: &[W<u8>] = &[];
}
