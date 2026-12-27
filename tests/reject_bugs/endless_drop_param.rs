// flags: --emit=metadata
// Nobody uses these parameters, or calls the fns.
struct Grows<T> {
    value: Option<T>,
    next: Option<Box<Grows<Option<T>>>>,
}
fn of_generic<T>(_n: u8, _: Grows<T>) {} //~ ERROR overflow while adding drop-check rules for `Grows<T>`
fn of_number(#[allow(unused)] x: Grows<u8>) {} //~ ERROR overflow while adding drop-check rules for `Grows<u8>`
fn lent<T>(_x: &Grows<T>) {}
fn main() {}
