//@ a.rs:
pub struct Held<'a, T: ?Sized>(pub &'a T);
impl<'a, T: ?Sized> std::ops::Deref for Held<'a, T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.0
    }
}
//@ main.rs: a
// Only the place is named, so nobody needs the size: see also run_bugs/let_unsized_place.rs.
fn main() {
    let text = String::from("xy");
    let _: [u8] = (*a::Held(&text)).as_bytes()[..];
    let _: str = (*a::Held(&*text));
    println!("{text}");
}
//@ expected
xy
