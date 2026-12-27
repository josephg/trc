// flags: --emit=metadata
// Also when nothing but metadata is made, as in `cargo check`.
struct Grows<T> {
    value: Option<T>,
    next: Option<Box<Grows<Option<T>>>>,
}
struct Returns<T, U> {
    values: (Option<T>, Option<U>),
    next: Option<Box<Returns<U, T>>>,
}
struct Behind<'a, T>(Option<T>, Option<&'a Behind<'a, Option<T>>>);
fn of_grows<T>(x: &Grows<T>) -> bool {
    x.value.is_some() || x.next.is_some()
}
fn main() {
    let _right = (Returns::<u8, u16> { values: (None, None), next: None }, Behind::<u8>(None, None));
    let _wrong: Grows<u8> = Grows { value: None, next: None }; //~ ERROR overflow while adding drop-check rules for `Grows<u8>`
}
