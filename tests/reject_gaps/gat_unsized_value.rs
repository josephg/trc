trait Lend {
    type Item<T: ?Sized>;
}
struct Wrap<T>(T);
impl Lend for u8 {
    type Item<T: ?Sized> = Wrap<T>; //~ ERROR
}

fn main() {}
