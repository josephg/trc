trait A {
    fn f(&self) -> u32;
}
struct S;
struct R;
impl A for S {
    fn f(&self) -> u32 {
        1
    }
}
fn g<T>(t: &T)
where
    T: A,
{
}
fn main() {
    g(&R);
}
