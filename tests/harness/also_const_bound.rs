// The first fn has a `[const]` in its header. As a test the crate gets a `main` that nobody wrote, which has no header.
#![feature(const_trait_impl)]
const fn call<T: [const] Fn(i32) -> i32 + Copy>(f: T) -> i32 {
    f(4)
}
const fn twice(x: i32) -> i32 {
    x * 2
}
const EIGHT: i32 = call(twice);
#[test]
fn eight() {
    assert_eq!(EIGHT, 8);
}
