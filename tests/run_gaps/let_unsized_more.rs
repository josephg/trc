// A place without a size on the right of patterns that do not move it.
use std::cell::Cell;
struct Loud<'a>(&'a Cell<u32>);
impl Drop for Loud<'_> {
    fn drop(&mut self) { self.0.set(self.0.get() + 1); }
}
struct Named { s: Box<str> }
fn main() {
    let s: &str = "ab";
    let _: str = *s;
    let (_): str = *s;
    let _: str = *(&*s);
    let _: str = *s else { return };
    let t = Named { s: "a".into() };
    let _: str = *t.s;
    let ref r: str = *t.s;
    assert_eq!(r, "a");
    let [x, ..]: [i32] = *Box::<[i32]>::from([1]) else { return };
    assert_eq!(x, 1);
    let ref x: [_] = [1, 2][..];
    assert_eq!(x.len(), 2);
    let _: [&'static str] = *Box::<[_]>::from(["a"]);
    let _: [u64] = [1, 2][..];
    let ref v: [Vec<u8>] = [Vec::new()][..];
    assert_eq!(v.len(), 1);
    let n = Cell::new(0);
    let b: Box<[Loud]> = Box::new([Loud(&n)]);
    let _: [Loud] = *b;
    assert_eq!(n.get(), 0);
    let ref r: [Loud] = *b;
    assert_eq!((r.len(), n.get()), (1, 0));
    let _: [Loud] = *Box::<[Loud]>::from([Loud(&n)]);
    assert_eq!(n.get(), 1);
}
