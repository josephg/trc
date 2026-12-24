struct P { a: i32, v: Vec<i32> }
fn id<T>(t: T) -> T { t }
static S: i32 = 1;
static mut M: i32 = 1;
fn main() {
fn f(a: i32) {
a = 2; //~ cannot assign to immutable argument `a`
id(a); } f(1);
}
