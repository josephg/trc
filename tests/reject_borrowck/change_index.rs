struct P { a: i32, v: Vec<i32> }
fn id<T>(t: T) -> T { t }
static S: i32 = 1;
static mut M: i32 = 1;
fn main() {
let a = [1, 2];
a[id(0)] = 2; //~ cannot assign to `a[..]`, as `a` is not declared as mutable
}
