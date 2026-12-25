trait Lend {
    type Item<T: ?Sized>;
}
impl Lend for u8 {
    type Item<T> = T; //~ ERROR
}

fn main() {}
