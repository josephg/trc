// Nothing is stored, so no size is needed.
trait Bar {}
struct A<const N: usize>([u8; N]);
fn main() {
    let _: dyn Bar;
    let _: str;
    let _: [u8];
    // The type is read once: each `_` in it is one unknown.
    let _: A<_> = A([1u8, 2]);
    let _: [u8; _] = [1, 2, 3];
}
