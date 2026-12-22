trait A {
    fn f(&self) {}
}
struct S;
struct R;
impl A for S
where
    R: A,
{
}
impl A for R
where
    S: A,
{
}
fn main() {
    S.f();
}
