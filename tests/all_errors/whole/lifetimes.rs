// Where a lifetime can be declared.
fn life(a: &'a u8) {}
struct Life(&'a u8);
struct Second<T>(&'a u8, T);
trait Trait {
    fn f(&'a self);
}
impl Second<u8> {
    fn b(a: &'a u8) {}
}
fn main() {}
