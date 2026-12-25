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
    // A place with a value of such a type is only named.
    let _: str = *"a";
    let (_, s) = (0, String::from("xy"));
    let _: str = *s;
    let _: str = (s[1..]);
    let _: [u8] = s.as_bytes()[..];
    let _: dyn std::fmt::Debug = *(&1 as &dyn std::fmt::Debug);
    assert_eq!(s, "xy");
}
