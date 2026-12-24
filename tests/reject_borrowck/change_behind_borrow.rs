struct P { a: i32, v: Vec<i32> }
fn id<T>(t: T) -> T { t }
static S: i32 = 1;
static mut M: i32 = 1;
fn main() {
let p = P { a: 1, v: vec![] }; let r = &p;
r.v.push(1); //~ cannot borrow `r.v` as mutable, as it is behind a `&` reference
}
