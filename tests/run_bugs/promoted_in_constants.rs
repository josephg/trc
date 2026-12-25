// Borrowed temporaries of constants that no `let` rule keeps are promoted, also a `None` whose type has a cell.
const A: Option<&[u8]> = Option::<&[u8]>::Some(&[1, 2]);
const B: Option<&u8> = <Option<_>>::Some(&3);
struct S { a: &'static [u8] }
type O<T> = Option<T>;
static C: O<&S> = O::Some(&S { a: &[1] });
const D: [&[u8]; 1] = [&[1]; 1];
struct Y<T>(T); unsafe impl<T> Sync for Y<T> {}
static E: Y<[&Option<std::cell::Cell<u8>>; 3]> = Y([&None; 3]);
fn main() { println!("{}", E.0.iter().all(|x| x.is_none())); println!("{A:?} {B:?} {:?} {:?}", C.unwrap().a, D); }
