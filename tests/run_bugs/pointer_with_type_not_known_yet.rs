// What a fn pointer binds has its place behind types that are not known yet when the pointer's type is made.
trait Of: 'static {
    type V<'a>: Clone;
}
struct Text;
impl Of for Text {
    type V<'a> = String;
}
struct Given<'a, D: Of + ?Sized>(D::V<'a>);
type Pair<D> = for<'a> fn(Given<'a, D>) -> (<D as Of>::V<'a>, &'a u8);
type Res<D> = for<'a> fn(Given<'a, D>) -> Result<<D as Of>::V<'a>, &'a u8>;

fn pair<D: Of>(_: Pair<D>) -> std::any::TypeId {
    std::any::TypeId::of::<Pair<D>>()
}
fn res<D: Of>(f: Res<D>) -> Res<D> {
    f
}
fn plain<T>(f: for<'a> fn((T, &'a u8)) -> u8) -> for<'a> fn((T, &'a u8)) -> u8 {
    f
}
fn all<D: Of>(l: Vec<Pair<D>>, m: Vec<Res<D>>) -> (usize, usize) {
    let ids = l.into_iter().map(pair).filter(|x| *x == std::any::TypeId::of::<Pair<D>>());
    (ids.count(), m.into_iter().map(res).count())
}
fn by_reference<'x>(x: &'x u8, l: Vec<for<'a> fn((&'x u8, &'a u8)) -> u8>) -> u8 {
    l.into_iter().map(plain).map(|f| f((x, &2))).sum()
}
fn main() {
    println!("{:?}", all::<Text>(vec![|x| (x.0, &1), |x| (x.0, &2)], vec![|x| Ok(x.0)]));
    println!("{}", by_reference(&5, vec![|(a, b)| a + b, |(a, b)| a * b]));
}
