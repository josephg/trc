// A bound of an associated type that is known says the same as another one: once is enough. And whether a bound holds
// may have no end, which is nobody's matter as long as nothing needs it.
trait Named {
    type Is<'a>
    where
        Self: 'a;
}
trait Bound<'a> {
    fn n(&self) -> u32;
}
impl Named for u32 {
    type Is<'a> = u32;
}
impl<'a> Bound<'a> for u32 {
    fn n(&self) -> u32 {
        *self + 1
    }
}
fn with_bound<'a, T: Bound<'a>>(t: &T) -> u32 {
    t.n()
}
fn twice<'a, T: 'a>(t: T) -> u32
where
    T: Named<Is<'a> = T> + Bound<'a>,
    T::Is<'a>: Bound<'a>,
{
    with_bound::<'_, T>(&t)
}

trait Raw<'a> {
    fn baz() {}
}
impl<'a> Raw<'a> for () where (): Raw<'a> {}
trait User {
    fn bar() {}
}
#[allow(dead_code)]
impl<'a> User for ()
where
    (): Raw<'a>,
{
    fn bar() {
        <() as Raw>::baz();
    }
}

fn main() {
    assert_eq!(twice(4u32), 5);
}
