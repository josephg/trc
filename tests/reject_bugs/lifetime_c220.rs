macro_rules! m { ($t:ty) => { fn f(x: u8) -> $t { loop {} } } } m!(&u8); fn main() {}
