// Associated types that a supertrait has settled need not be written in `dyn`.
use std::fmt::Debug;
trait Base { type Output: Debug; fn get(&self) -> Self::Output; }
trait Plain: Base<Output = i32> {}
trait Of<T>: Base<Output = Vec<T>> {}
trait Both: Base<Output = Self::Target> { type Target: Debug; }
struct S;
impl Base for S { type Output = i32; fn get(&self) -> i32 { 4 } }
impl Plain for S {}
impl Both for S { type Target = i32; }
struct V;
impl Base for V { type Output = Vec<u8>; fn get(&self) -> Vec<u8> { vec![1, 2] } }
impl Of<u8> for V {}
fn main() {
    let a: &dyn Plain = &S;
    let b: &dyn Of<u8> = &V;
    let c: &dyn Both<Target = i32, Output = i32> = &S;
    println!("{} {:?} {}", a.get(), b.get(), c.get());
}
