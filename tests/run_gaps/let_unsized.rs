// Nothing is stored, so no size is needed.
trait Bar {}
fn main() {
    let _: dyn Bar;
    let _: str;
    let _: [u8];
    // The type is read once: each `_` in it is one unknown.
    let _: Vec<_> = vec![1u8];
    let _: Result<_, ()> = Ok("a".len());
}
