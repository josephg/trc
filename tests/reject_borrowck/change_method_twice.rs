struct P { a: i32, v: Vec<i32> }
fn id<T>(t: T) -> T { t }
static S: i32 = 1;
static mut M: i32 = 1;
fn main() {
let v = vec![1]; //~ cannot borrow `v` as mutable, as it is not declared as mutable
v.push(2);
v.push(3);
}
