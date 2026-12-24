struct P { a: i32, v: Vec<i32> }
fn id<T>(t: T) -> T { t }
static S: i32 = 1;
static mut M: i32 = 1;
fn main() {
let b = Box::new(1);
*b = 2; //~ cannot assign to `*b`, as `b` is not declared as mutable
}
