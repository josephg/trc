// lifetime
struct Bo<'a>(&'a str);
trait P<'i, const V: u8, const W: u8> { type O; fn f(s: &'i str) -> Self::O; }
type A<'i, const V: u8, const W: u8> = <() as P<'i, V, W>>::O;
type B<const V: u8, T> = Option<T>;
impl<'i> P<'i, 1, 2> for () { type O = Bo<'i>; fn f(s: &'i str) -> Bo<'i> { Bo(s) } }
fn c<'i>(s: Option<&'i str>) -> Option<Bo<'static>> { s.map(<() as P<'i, 1, 2>>::f) } //~ ERROR
fn main() {}
