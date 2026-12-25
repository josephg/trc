// Nothing is stored, so no size is needed.
trait Bar {}
fn main() {
    let _: dyn Bar;
    let _: str;
    let _: [u8];
}
