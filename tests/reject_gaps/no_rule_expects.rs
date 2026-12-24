macro_rules! list {
    ($($key:ident : $value:expr),*) => {};
    (nothing) => {};
}

fn main() {
    list! {
        a: 1,
        b = 2 //~ ERROR
    }
}
