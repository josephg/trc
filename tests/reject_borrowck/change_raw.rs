struct P { a: i32, v: Vec<i32> }
fn id<T>(t: T) -> T { t }
static S: i32 = 1;
static mut M: i32 = 1;
fn main() {
let x = 1; let r = &raw const x;
unsafe { *r = 2; } //~ cannot assign to `*r`, which is behind a `*const` pointer
}
