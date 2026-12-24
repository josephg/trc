struct P { a: i32, v: Vec<i32> }
fn id<T>(t: T) -> T { t }
static S: i32 = 1;
static mut M: i32 = 1;
fn main() {
let x; for i in 0..3 {
x = i; //~ cannot assign twice to immutable variable `x`
}
}
