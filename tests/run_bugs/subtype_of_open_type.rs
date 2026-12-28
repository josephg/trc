// rustc takes this, and we say E0308 with the borrow checker on. `let y = x` with a type that is still open makes one type
// of both here; rustc notes that one is a subtype of the other, so that `x` can become `for<'a> fn(&'a ())` and `y`
// `fn(&'static ())` later. That is for type inference to mend, not for the borrow checker: it sees one type only.
fn to_inv<T>(x: Option<T>) -> Inv<T> {
    Inv(None)
}
#[derive(Copy, Clone)]
struct Inv<T>(Option<*mut T>);
fn main() {
    let x = None;
    let y = x;
    let x = to_inv(x);
    let y = to_inv(y);
    let a = (Inv::<fn(&())>(None), Inv::<fn(&'static ())>(None));
    let mut w = (x, y);
    w = a;
}
