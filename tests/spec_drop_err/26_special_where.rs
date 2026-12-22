// E0367: the same in a where-clause
trait Tr {}
impl Tr for u8 {}
struct S<T> {
    v: T,
}
impl<T> Drop for S<T>
where
    T: Tr,
{
    fn drop(&mut self) {}
}
fn main() {
    let _s = S { v: 1u8 };
}
