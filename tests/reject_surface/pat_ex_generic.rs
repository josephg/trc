enum O<T> { S(T), N }
fn f<T>(x: O<T>) -> i32 { match x { O::S(_) => 1 } }
fn main() {}
