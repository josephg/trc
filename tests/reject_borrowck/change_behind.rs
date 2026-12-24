struct P { a: i32, v: Vec<i32> }
fn id<T>(t: T) -> T { t }
static S: i32 = 1;
static mut M: i32 = 1;
fn main() {
let mut p = P { a: 1, v: vec![] }; p.a = 3; let r = &p;
r.a = 2; //~ cannot assign to `r.a`, which is behind a `&` reference
}
