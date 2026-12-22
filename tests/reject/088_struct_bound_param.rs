trait B {}
struct W<T: B>(T);
fn f<T>(x: W<T>) {}
fn main() {}
