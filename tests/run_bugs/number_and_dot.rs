// `0.` in front of a space is one token, the number of a field and the dot behind it.
struct Inner {
    value: u8,
}
impl Inner {
    fn get(&self) -> u8 {
        self.value
    }
}
fn main() {
    #[rustfmt::skip]
    let print = |x: &(Inner, (Inner, u8))| println!("{} {} {} {}", x.0. value, x.0. get(), x.1.0. value, x.1. 1);
    print(&(Inner { value: 1 }, (Inner { value: 2 }, 3)));
}
