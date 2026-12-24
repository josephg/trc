struct P { a: i32, v: Vec<i32> }
fn id<T>(t: T) -> T { t }
static S: i32 = 1;
static mut M: i32 = 1;
fn main() {
let x = 1;
let y = &mut x; //~ cannot borrow `x` as mutable, as it is not declared as mutable
*y = 2;
}
