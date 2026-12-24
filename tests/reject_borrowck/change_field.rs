struct P { a: i32, v: Vec<i32> }
fn id<T>(t: T) -> T { t }
static S: i32 = 1;
static mut M: i32 = 1;
fn main() {
let p = P { a: 1, v: vec![] };
p.a = 2; //~ cannot assign to `p.a`, as `p` is not declared as mutable
}
