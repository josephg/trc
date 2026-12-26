#![feature(unboxed_closures)]
// With this feature `Tr(A, B) -> C` is `Tr<(A, B), Output = C>` for every trait.
trait Tr<T, V = T> {
    type Output;
    fn both(&self, t: T, v: V) -> Self::Output;
}
struct Add;
impl Tr<(u32, u32)> for Add {
    type Output = u32;
    fn both(&self, t: (u32, u32), v: (u32, u32)) -> u32 {
        t.0 * v.0 + t.1 * v.1
    }
}
fn main() {
    let sugar: &dyn Tr(u32, u32) -> u32 = &Add;
    let plain: &dyn Tr<(u32, u32), Output = u32> = sugar;
    println!("{}", plain.both((2, 3), (4, 5)));
}
