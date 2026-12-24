struct P { a: i32, v: Vec<i32> }
fn id<T>(t: T) -> T { t }
static S: i32 = 1;
static mut M: i32 = 1;
fn main() {
let mut x = 1; let c = || x += 1;
c(); //~ cannot borrow `c` as mutable, as it is not declared as mutable
}
