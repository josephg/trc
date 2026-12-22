fn mk<T>() -> T { loop {} } struct V<T>(T); trait T { type A; fn m(); } fn f(x: &V<str>) {} fn main() {}
