// E0275: the proof needs itself on ever larger types; must end at a limit
trait Tr {
    fn m(&self) -> i64;
}
struct W<T>(T);
impl<T> Tr for T
where
    W<T>: Tr,
{
    fn m(&self) -> i64 {
        1
    }
}
fn main() {
    1u8.m();
}
