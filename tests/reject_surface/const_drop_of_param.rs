const fn any<T>(_: T) {} //~ ERROR
struct S<T>(T, u8);
impl<T> S<T> {
    const fn second(self) -> u8 { self.1 } //~ ERROR
}
const fn given<T>(a: Option<T>, or: T) -> T { //~ ERROR
    match a {
        Some(a) => a,
        None => or,
    }
}
fn main() {}
