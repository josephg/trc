fn mk<T>() -> T { loop {} } struct V<T>(T); trait T { type A; fn m(); } struct G<T: ?Sized>(T, i32); fn main() {}
