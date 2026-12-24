struct P { a: i32, v: Vec<i32> }
fn id<T>(t: T) -> T { t }
static S: i32 = 1;
static mut M: i32 = 1;
fn main() {
let x = 1; let c = || { //
x = 2; //~ cannot assign to `x`, as it is not declared as mutable
}; let mut c = c; c();
}
