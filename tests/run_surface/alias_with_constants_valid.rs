struct Bo<'a>(&'a str);
trait P<'i, const V: u8, const W: u8> { type O; fn f(s: &'i str) -> Self::O; }
type A<'i, const V: u8, const W: u8> = <() as P<'i, V, W>>::O;
type B<const V: u8, T> = Option<T>;
impl<'i> P<'i, 1, 2> for () { type O = Bo<'i>; fn f(s: &'i str) -> Bo<'i> { Bo(s) } }
fn b<'i>(s: &'i str) -> A<'i, 1, 2> { Bo(s) }
fn d<'i>(s: Option<&'i str>) -> Option<Bo<'i>> { let mut n = 1; let r = &mut n; *r = 2; s.map(<() as P<'_, 1, 2>>::f) }
fn f<'i>(s: &'i str) -> B<1, &'i str> { Some(s) }
fn main() {}
