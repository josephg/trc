trait Seq<T> {
    type Item<'a>
    where
        Self: 'a;
    fn own<'b: 'b>(item: &'b T);
}
struct A<T, S>(T, S);
impl<T, S> Seq<T> for A<T, S> {
    type Item<'a>
        = &'a T
    where
        Self: 'a;
    fn own<'b: 'b>(_: &'b T)
    where
        S: 'b,
    {
    }
}
fn main() {}
