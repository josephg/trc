trait Lend {
    type Item<T>;
}
impl Lend for u8 {
    type Item<T: ?Sized> = Box<T>; //~ ERROR
}

fn main() {}
