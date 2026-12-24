struct P { a: i32, v: Vec<i32> }
fn id<T>(t: T) -> T { t }
static S: i32 = 1;
static mut M: i32 = 1;
fn main() {
let mut x = 1; let ref mut y = x;
y = id(y); //~ cannot assign twice to immutable variable `y`
}
