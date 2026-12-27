// What `assert_eq!` and its kin compare is of two types.
fn main() {
    let (a, b) = (1i64, 1u8);
    assert_eq!(a, b);
    assert_eq!(a, b, "text {a}");
    std::assert_eq!(a + 1, b);
    assert_eq!(1, true);
    assert_ne!(a, b);
    debug_assert_eq!(a, b);
}
