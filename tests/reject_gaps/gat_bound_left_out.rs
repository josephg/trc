trait Lend {
    type Item<T: Copy>;
}
impl Lend for u8 {
    type Item<T> = T; //~ ERROR
}

fn main() {}
