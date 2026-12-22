// E0308: assert_eq! of two types
fn main() {
    let (a, b) = (1i64, 1u8);
    assert_eq!(a, b);
}
