// E0277: a parameter without the bound is passed on to a fn that needs it
trait Tr {
    fn m(&self) -> i64;
}
impl Tr for u8 {
    fn m(&self) -> i64 {
        1
    }
}
fn need<T: Tr>(t: &T) -> i64 {
    t.m()
}
fn f<T>(t: &T) -> i64 {
    need(t)
}
fn main() {
    f(&1u8);
}
