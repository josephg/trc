// What an associated type of `{integer}` is stays open while several impls are possible. All that ask for it mean the
// same type, which here only the second argument tells.
trait Archive {
    type Archived;
}
#[derive(Debug, PartialEq)]
struct Little(i32);
impl Archive for i32 {
    type Archived = Little;
}
impl Archive for u8 {
    type Archived = u8;
}
impl PartialEq<Little> for i32 {
    fn eq(&self, other: &Little) -> bool {
        *self == other.0
    }
}
fn both<T: Archive>(x: T, a: T::Archived) -> (T, T::Archived) {
    (x, a)
}
fn with<T: Archive>(x: &T, a: T::Archived, f: impl Fn(&T, &T::Archived) -> bool) -> bool {
    f(x, &a)
}
fn main() {
    let (x, a) = both(24, Little(24));
    println!("{} {}", x == a, with(&5, Little(6), |x, a| x == a));
}
